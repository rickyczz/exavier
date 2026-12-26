// SPDX-License-Identifier: GPL-3.0-or-later
use crate::prefs::Preferences;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    net::IpAddr,
    time::{Duration, Instant},
};
use sysinfo::{Disks, Networks, ProcessRefreshKind, ProcessesToUpdate, System};
use windows::{
    core::{w, PCWSTR},
    Win32::System::{Performance::*, Power::*},
};

// Windows counts GPU time per process *per engine*. Aggregate by adapter/engine
// and take the busiest engine, instead of summing mutually parallel engines.
fn busiest_engine<'a>(samples: impl Iterator<Item = (&'a str, f64)>) -> Option<f64> {
    let mut engines: HashMap<&str, f64> = HashMap::new();
    for (key, v) in samples {
        if !v.is_finite() || v < 0.0 {
            continue;
        }
        let Some((_, engine)) = key.split_once("_luid_") else {
            continue;
        };
        *engines.entry(engine).or_default() += v;
    }
    engines
        .values()
        .copied()
        .reduce(f64::max)
        .map(|n| n.clamp(0.0, 100.0).round())
}
struct Gpu {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}
impl Gpu {
    fn new() -> Option<Self> {
        unsafe {
            let mut query = PDH_HQUERY::default();
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
                return None;
            }
            let mut g = Self {
                query,
                counter: PDH_HCOUNTER::default(),
            };
            if PdhAddEnglishCounterW(
                g.query,
                w!("\\GPU Engine(*)\\Utilization Percentage"),
                0,
                &mut g.counter,
            ) != 0
            {
                return None;
            }
            PdhCollectQueryData(query);
            Some(g)
        }
    }
    fn sample(&self) -> Option<f64> {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            let (mut bytes, mut count) = (0, 0);
            if PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut bytes,
                &mut count,
                None,
            ) != PDH_MORE_DATA
                || bytes > 16_777_216
            {
                return None;
            }
            let mut buffer = vec![0u64; (bytes as usize).div_ceil(8)];
            let ptr = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            if PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut bytes,
                &mut count,
                Some(ptr),
            ) != 0
                || count as usize * std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()
                    > buffer.len() * 8
            {
                return None;
            }
            let data = std::slice::from_raw_parts(ptr, count as usize)
                .iter()
                .filter(|item| item.FmtValue.CStatus <= 1 && !item.szName.is_null())
                .filter_map(|item| {
                    Some((
                        item.szName.to_string().ok()?,
                        item.FmtValue.Anonymous.doubleValue,
                    ))
                })
                .collect::<Vec<_>>();
            busiest_engine(data.iter().map(|(n, v)| (n.as_str(), *v)))
        }
    }
}
impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}

pub fn power() -> Value {
    let mut p = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut p) }.is_err() {
        return Value::Null;
    }
    let battery = (p.BatteryFlag != 255 && p.BatteryFlag & 128 == 0 && p.BatteryLifePercent <= 100)
        .then_some(p.BatteryLifePercent);
    json!({"battery":battery,"ac":(p.ACLineStatus!=255).then_some(p.ACLineStatus==1),
        "charging":battery.is_some()&&p.BatteryFlag&8!=0,"saver":p.SystemStatusFlag!=0,
        "seconds":(p.BatteryLifeTime!=u32::MAX).then_some(p.BatteryLifeTime)})
}

#[derive(Default)]
pub struct Monitor {
    system: Option<System>,
    gpu: Option<Gpu>,
    gpu_attempt: Option<Instant>,
    network: Option<Networks>,
    disks: Option<Disks>,
    disk_check: Option<Instant>,
    last_net: Option<Instant>,
    down: u64,
    up: u64,
    cycles: u32,
    prev_cpu: bool,
    alert_since: Option<Instant>,
    notified: bool,
}
impl Monitor {
    pub fn sample(&mut self, p: &Preferences, visible: bool) -> (Value, Option<String>) {
        let now = Instant::now();
        let mut v = json!({"uptime":System::uptime()});
        let mut alert = None;
        let cpu = p.active("monitorCPU")
            && (visible
                || p.active("alerts")
                || p.tray_icon == "cpu"
                || matches!(p.readout.as_str(), "cpu" | "summary"));
        let memory = p.active("monitorMemory")
            && (visible
                || p.active("alerts")
                || p.tray_icon == "memory"
                || matches!(p.readout.as_str(), "memory" | "summary"));
        if cpu || memory {
            let sys = self.system.get_or_insert_with(System::new);
            let mut hot = vec![];
            if cpu {
                sys.refresh_cpu_usage();
                if self.cycles % 10 == 0 || !self.prev_cpu {
                    sys.refresh_cpu_frequency();
                }
                if self.prev_cpu {
                    let load = sys.global_cpu_usage().round().clamp(0., 100.) as u32;
                    v["cpu"] = json!(load);
                    if load >= p.threshold {
                        hot.push(format!("CPU at {load}%"))
                    }
                }
                v["chip"] = json!(sys.cpus().first().map(|c| c.brand().trim()));
                v["threads"] = json!(sys.cpus().len());
                v["cores"] = json!(System::physical_core_count());
                v["frequency"] = json!(sys.cpus().first().map(|c| c.frequency()));
                if visible && self.prev_cpu {
                    v["logical"] = json!(sys
                        .cpus()
                        .iter()
                        .map(|c| c.cpu_usage().round())
                        .collect::<Vec<_>>());
                }
            }
            if memory {
                sys.refresh_memory();
                let used = sys.used_memory();
                let total = sys.total_memory();
                let load = ((used as f64 / total.max(1) as f64) * 100.).round() as u32;
                v["memory"] = json!(load);
                v["used"] = json!(used);
                v["total"] = json!(total);
                v["swap"] = json!(sys.used_swap());
                if load >= p.threshold {
                    hot.push(format!("Memory at {load}%"))
                }
            }
            if p.active("alerts") && !hot.is_empty() {
                if now
                    .duration_since(*self.alert_since.get_or_insert(now))
                    .as_secs()
                    >= p.alert_minutes as u64 * 60
                    && !self.notified
                {
                    alert = Some(hot.join(" · "));
                    self.notified = true;
                }
            } else {
                self.alert_since = None;
                self.notified = false
            }
            if visible {
                let mut kind = ProcessRefreshKind::nothing();
                if cpu {
                    kind = kind.with_cpu()
                }
                if memory {
                    kind = kind.with_memory()
                }
                sys.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
                let cnt = sys.cpus().len().max(1) as f32;
                let mut rows = sys
                    .processes()
                    .values()
                    .filter(|pr| pr.pid().as_u32() > 4)
                    .map(|pr| {
                        (
                            pr.name()
                                .to_string_lossy()
                                .trim_end_matches(".exe")
                                .to_owned(),
                            (pr.cpu_usage() / cnt * 10.).round() / 10.,
                            pr.memory(),
                        )
                    })
                    .collect::<Vec<_>>();
                if memory {
                    rows.sort_unstable_by_key(|row| std::cmp::Reverse(row.2));
                    v["ramApps"] =
                        json!(rows.iter().take(8).map(|r| (&r.0, r.2)).collect::<Vec<_>>());
                }
                if cpu && self.prev_cpu {
                    rows.sort_unstable_by(|a, b| b.1.total_cmp(&a.1));
                    v["cpuApps"] =
                        json!(rows.iter().take(8).map(|r| (&r.0, r.1)).collect::<Vec<_>>());
                }
            }
        } else {
            self.system = None;
            self.alert_since = None;
            self.notified = false;
        }
        self.prev_cpu = cpu;
        if p.active("monitorGPU") && visible {
            if self.gpu.is_none()
                && self
                    .gpu_attempt
                    .is_none_or(|t| t.elapsed() >= Duration::from_secs(60))
            {
                self.gpu = Gpu::new();
                self.gpu_attempt = Some(now);
            }
            v["gpu"] = json!(self.gpu.as_ref().and_then(Gpu::sample));
        } else {
            self.gpu = None;
            self.gpu_attempt = None
        }
        if p.active("monitorPower") && (visible || p.tray_icon == "battery") {
            v["power"] = power()
        }
        if p.active("monitorDisk") && visible {
            let d = self.disks.get_or_insert_with(Disks::new);
            if self
                .disk_check
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(15))
            {
                d.refresh(true);
                self.disk_check = Some(now);
            }
            v["disks"]=json!(d.list().iter().filter(|d|d.total_space()>0).map(|d|{
                json!({"mount":d.mount_point().to_string_lossy(),"name":d.name().to_string_lossy(),"total":d.total_space(),"free":d.available_space(),
                    "type":d.file_system().to_string_lossy(),"removable":d.is_removable()})
            }).collect::<Vec<_>>());
        } else {
            self.disks = None;
            self.disk_check = None
        }
        if p.active("monitorNetwork")
            && (visible || matches!(p.readout.as_str(), "network" | "summary"))
        {
            let net = self.network.get_or_insert_with(Networks::new);
            net.refresh(true);
            let (mut rx, mut tx) = (0u64, 0u64);
            for adapter in net.values() {
                // Use the existing traffic filter, but send only aggregate counters to the UI.
                if !adapter.ip_networks().iter().any(|n| {
                    matches!(n.addr, IpAddr::V4(a) if !a.is_loopback() && !a.is_link_local() && !a.is_unspecified())
                }) {
                    continue;
                }
                rx = rx.saturating_add(adapter.received());
                tx = tx.saturating_add(adapter.transmitted());
            }
            let dt = self
                .last_net
                .map(|at| now.duration_since(at).as_secs_f64())
                .unwrap_or(0.);
            if dt > 0.01 {
                self.down = self.down.saturating_add(rx);
                self.up = self.up.saturating_add(tx);
            }
            v["network"] = json!({
                "down": if dt > 0.01 { (rx as f64 / dt).round() } else { 0. },
                "up": if dt > 0.01 { (tx as f64 / dt).round() } else { 0. },
                "received": self.down,
                "sent": self.up,
            });
            self.last_net = Some(now);
        } else {
            self.last_net = None;
            self.network = None;
            if !p.active("monitorNetwork") {
                self.down = 0;
                self.up = 0;
            }
        }
        self.cycles = self.cycles.wrapping_add(1);
        (v, alert)
    }
    pub fn reset_network(&mut self) {
        self.down = 0;
        self.up = 0;
        self.last_net = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gpu_uses_busiest_not_sum() {
        let samples = [
            ("pid_2_luid_1_eng_3", 22.),
            ("pid_1_luid_1_eng_3", 24.),
            ("pid_3_luid_2_eng_2", 33.),
        ];
        assert_eq!(busiest_engine(samples.into_iter()), Some(46.));
        assert!(busiest_engine([("bad", 0.)].into_iter()).is_none());
    }
    #[test]
    fn network_exposes_only_aggregate_traffic() {
        let mut p = Preferences::default();
        p.installed.retain(|id| id == "monitorNetwork");
        let mut m = Monitor::default();
        let (r, _) = m.sample(&p, true);
        let stats = r["network"].as_object().expect("network stats");
        assert_eq!(stats.len(), 4);
        for field in ["down", "up", "received", "sent"] {
            assert!(stats[field].is_number());
        }
    }
    #[test]
    fn missing_features_are_not_sampled() {
        let mut p = Preferences::default();
        p.installed.clear();
        let mut m = Monitor::default();
        let (r, _) = m.sample(&p, true);
        assert!(r.get("cpu").is_none() && r.get("network").is_none() && m.gpu.is_none());
    }
}
