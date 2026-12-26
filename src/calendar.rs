// SPDX-License-Identifier: GPL-3.0-or-later
//! A single, explicitly chosen, read-only subscription. Only metadata and
//! requested months cross into the UI. Credentials never enter Preferences.
use crate::{
    download,
    ical::{self, Agenda},
    prefs,
    shell::{self, Event},
};
use anyhow::{bail, ensure, Context, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    io::Read,
    path::{Component, Path, PathBuf, Prefix},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::{LocalFree, HLOCAL},
        Security::Cryptography::{
            CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        },
    },
};

#[derive(Clone, Serialize, Deserialize)]
pub(crate) enum Source {
    File(PathBuf),
    Link(String),
}

struct Feed<'a> {
    host: &'a str,
    path: &'a str,
    provider: &'static str,
}
fn feed(text: &str) -> Result<Feed<'_>> {
    const ERROR: &str = "Paste a Google Calendar iCal address or an iCloud calendar sharing link.";
    ensure!(
        text.len() <= 4096
            && text.bytes().all(|c| c.is_ascii_graphic())
            && !text.contains(['#', '\\', '"', '<', '>']),
        ERROR
    );
    let url = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("webcal://"))
        .context(ERROR)?;
    let pos = url.find('/').context(ERROR)?;
    let (host, path) = url.split_at(pos);
    ensure!(
        !path.contains('?') && !path.contains("//") && !path.contains("/.."),
        ERROR
    );
    let provider = if host == "calendar.google.com" {
        let fields = path
            .strip_prefix("/calendar/ical/")
            .context(ERROR)?
            .split('/')
            .collect::<Vec<_>>();
        ensure!(
            fields.len() == 3
                && !fields[0].is_empty()
                && (fields[1] == "public"
                    || fields[1]
                        .strip_prefix("private-")
                        .is_some_and(|v| !v.is_empty()))
                && matches!(fields[2], "basic.ics" | "full.ics"),
            ERROR
        );
        "Google Calendar"
    } else {
        let valid = host == "caldav.icloud.com"
            || host
                .strip_suffix("-caldav.icloud.com")
                .and_then(|s| s.strip_prefix('p'))
                .is_some_and(|s| {
                    (1..=4).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
                });
        ensure!(
            valid
                && path
                    .strip_prefix("/published/")
                    .is_some_and(|s| !s.is_empty()),
            ERROR
        );
        "Apple Calendar"
    };
    Ok(Feed {
        host,
        path,
        provider,
    })
}

fn protect(data: &[u8], encrypt: bool) -> Result<Vec<u8>> {
    ensure!(
        !data.is_empty() && data.len() <= 128 * 1024,
        "Invalid calendar settings."
    );
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if encrypt {
            CryptProtectData(
                &input,
                PCWSTR::null(),
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )?;
        } else {
            CryptUnprotectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )?;
        }
        ensure!(
            !output.pbData.is_null(),
            "Windows could not protect this connection."
        );
        let bytes = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(output.pbData.cast())));
        Ok(bytes)
    }
}
impl Source {
    fn validate(&self) -> Result<&'static str> {
        match self {
            Self::File(file) => {
                let local = matches!(file.components().next(),Some(Component::Prefix(p)) if matches!(p.kind(),Prefix::Disk(_)));
                ensure!(
                    local
                        && file.is_absolute()
                        && file
                            .extension()
                            .is_some_and(|s| s.eq_ignore_ascii_case("ics")),
                    "Choose a local .ics file."
                );
                Ok("Local iCalendar")
            }
            Self::Link(text) => Ok(feed(text)?.provider),
        }
    }
    fn load(path: &Path) -> Result<Self> {
        ensure!(
            path.metadata()?.len() <= 128 * 1024,
            "Invalid calendar settings."
        );
        let source: Self = serde_json::from_slice(&protect(&fs::read(path)?, false)?)?;
        source.validate()?;
        Ok(source)
    }
    fn store(&self, path: &Path) -> Result<()> {
        self.validate()?;
        prefs::write_atomic(path, &protect(&serde_json::to_vec(self)?, true)?)
    }
    fn read(&self, cancel: &AtomicBool) -> Result<Agenda> {
        self.validate()?;
        let bytes = match self {
            Self::File(path) => {
                let mut bytes = Vec::new();
                let file =
                    fs::File::open(path).context("The selected calendar file is unavailable.")?;
                file.take(ical::MAX_BYTES as u64 + 1)
                    .read_to_end(&mut bytes)
                    .context("Cannot read the calendar file.")?;
                bytes
            }
            Self::Link(link) => {
                let f = feed(link)?;
                download::calendar(f.host,f.path,cancel).map_err(|_|anyhow::anyhow!("Cannot refresh the calendar. Check the iCal address, sharing settings and connection."))?
            }
        };
        download::running(cancel)?;
        ical::parse(&bytes, Utc::now())
    }
    fn interval(&self) -> Duration {
        Duration::from_secs(if matches!(self, Self::File(_)) {
            60
        } else {
            900
        })
    }
}

#[derive(Default)]
pub(crate) struct Calendar {
    current: Option<Source>,
    pending: Option<Source>,
    agenda: Agenda,
    generation: u64,
    revision: u64,
    next: Option<Instant>,
    last: Option<i64>,
    error: Option<String>,
    cancel: Option<Arc<AtomicBool>>,
    inaccessible: bool,
}
impl Calendar {
    pub fn status(&self) -> Value {
        json!({"provider":self.current.as_ref().and_then(|s| s.validate().ok()),
          "connected":self.current.is_some()||self.inaccessible,
          "busy":self.cancel.is_some(),"last":self.last,"revision":self.revision,
          "error":self.error,"skipped":self.agenda.skipped,
          "minutes":self.current.as_ref().map(|s|s.interval().as_secs()/60)})
    }
    pub fn month(&self, year: i32, month: u32) -> Result<Value> {
        let mut rows = self.agenda.month(year, month)?;
        rows["revision"] = json!(self.revision);
        Ok(rows)
    }
    pub fn stop(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        if let Some(flag) = self.cancel.take() {
            flag.store(true, Ordering::Release);
        }
        self.pending = None;
        self.next = None;
    }
    pub fn configure(&mut self, dir: &Path, active: bool) {
        self.stop();
        self.current = None;
        self.inaccessible = false;
        self.agenda = Agenda::default();
        self.revision += 1;
        self.last = None;
        self.error = None;
        let path = dir.join("calendar.dat");
        if !active || !path.is_file() {
            return;
        }
        match Source::load(&path) {
            Ok(source) => {
                self.current = Some(source);
                self.next = Some(Instant::now());
            }
            Err(_) => {
                self.inaccessible = true;
                self.error = Some(
                    "Windows could not open this connection. Reconnect or disconnect it.".into(),
                );
            }
        }
    }
    pub fn disconnect(&mut self, dir: &Path) -> Result<()> {
        match fs::remove_file(dir.join("calendar.dat")) {
            Ok(()) => (),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(_) => bail!("Windows could not remove the calendar connection."),
        }
        self.configure(dir, false);
        Ok(())
    }
    pub fn tick(&mut self) -> bool {
        if !self.next.is_some_and(|t| Instant::now() >= t) {
            return false;
        }
        if let Err(e) = self.refresh(None) {
            self.error = Some(e.to_string());
            self.next = Some(Instant::now() + Duration::from_secs(900));
        }
        true
    }
    pub fn refresh(&mut self, replacement: Option<Source>) -> Result<()> {
        ensure!(
            self.cancel.is_none(),
            "A calendar refresh is already in progress."
        );
        let source = replacement
            .as_ref()
            .or(self.current.as_ref())
            .context("Choose a calendar first.")?
            .clone();
        source.validate()?;
        let flag = Arc::new(AtomicBool::new(false));
        let cancel = flag.clone();
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        std::thread::Builder::new()
            .name("calendar".into())
            .spawn(move || {
                let result = std::panic::catch_unwind(|| source.read(&cancel))
                    .map_err(|_| "Could not interpret this calendar.".to_owned())
                    .and_then(|r| r.map_err(|e| e.to_string()));
                if !cancel.load(Ordering::Acquire) {
                    shell::send(Event::CalendarReady(generation, result));
                }
            })
            .context("Cannot start the calendar worker.")?;
        self.pending = replacement;
        self.error = None;
        self.cancel = Some(flag);
        self.next = None;
        Ok(())
    }
    pub fn finish(&mut self, dir: &Path, seq: u64, result: Result<Agenda, String>) -> bool {
        if self.generation != seq || self.cancel.is_none() {
            return false;
        }
        self.cancel = None;
        let pending = self.pending.take();
        // Replace a working subscription only after validating the full feed
        // and saving its protected configuration successfully.
        let result = result.and_then(|agenda| {
            if let Some(source) = pending {
                source.store(&dir.join("calendar.dat")).map_err(|_| {
                    "Windows could not save the protected calendar connection.".to_owned()
                })?;
                self.current = Some(source);
                self.inaccessible = false;
            }
            Ok(agenda)
        });
        match result {
            Ok(agenda) => {
                self.agenda = agenda;
                self.last = Some(Utc::now().timestamp());
                self.revision += 1;
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
        self.next = self.current.as_ref().map(|s| Instant::now() + s.interval());
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Makes one unauthenticated HTTPS request for Google's public US holidays feed"]
    fn live_public_google() -> Result<()> {
        use chrono::Datelike;
        let source=Source::Link("https://calendar.google.com/calendar/ical/en.usa%23holiday%40group.v.calendar.google.com/public/basic.ics".into());
        let agenda = source.read(&AtomicBool::new(false))?;
        let mut count = 0;
        for month in 1..=12 {
            let value = agenda.month(Utc::now().year(), month)?;
            count += value["items"].as_array().unwrap().len();
        }
        ensure!(count > 0, "No events in this year's public calendar.");
        println!("Public Google iCal feed loaded {count} event occurrences for this year.");
        Ok(())
    }
    #[test]
    fn accepts_only_calendar_sharing_endpoints() {
        for x in [
            "https://calendar.google.com/calendar/ical/a%40example.org/private-123/basic.ics",
            "https://calendar.google.com/calendar/ical/example/public/basic.ics",
            "webcal://p34-caldav.icloud.com/published/2/Example-Token",
        ] {
            assert!(feed(x).is_ok())
        }
        for x in [
            "http://calendar.google.com/calendar/ical/a/public/basic.ics",
            "https://localhost/",
            "https://calendar.google.com@somewhere.invalid/calendar/ical/me/public/basic.ics",
            "https://calendar.google.com/calendar/ical/../public/basic.ics",
            "https://calendar.google.com/calendar/ical/a/public/basic.ics?redirect=",
            "webcal://not-caldav.icloud.com/published/2/link",
            "https://p99-caldav.icloud.com.elsewhere.invalid/published/2/link",
            "https://calendar.google.com/",
            "file:///C:/tmp/events.ics",
        ] {
            assert!(feed(x).is_err())
        }
    }
    #[test]
    fn saved_link_round_trip_and_status_redaction() {
        let sentinel = "EXAMPLE_ONLY_Not_A_Real_Address";
        let link =
            format!("https://calendar.google.com/calendar/ical/a/private-{sentinel}/basic.ics");
        let source = Source::Link(link.clone());
        let encrypted = protect(&serde_json::to_vec(&source).unwrap(), true).unwrap();
        assert!(!encrypted
            .windows(sentinel.len())
            .any(|s| s == sentinel.as_bytes()));
        let data = protect(&encrypted, false).unwrap();
        let Source::Link(v) = serde_json::from_slice::<Source>(&data).unwrap() else {
            panic!()
        };
        assert_eq!(v, link);
        let state = Calendar {
            current: Some(source),
            ..Default::default()
        };
        assert!(!state.status().to_string().contains(sentinel));
        assert_eq!(state.status()["provider"], "Google Calendar");
    }
    #[test]
    fn stale_refresh_cannot_restore_a_disconnected_calendar() {
        let mut calendar = Calendar {
            generation: 12,
            cancel: Some(Arc::new(AtomicBool::new(false))),
            ..Default::default()
        };
        calendar.configure(Path::new("."), false);
        assert!(!calendar.finish(Path::new("."), 12, Ok(Agenda::default())));
        assert_eq!(calendar.status()["connected"], false);
        assert_eq!(calendar.status()["busy"], false);
    }
    #[test]
    fn local_file_reload_replacement_and_disconnect() {
        let mut dir = std::env::temp_dir();
        dir.push(format!(
            "Exavier-ics-test-{}-{}",
            std::process::id(),
            Utc::now().timestamp_micros()
        ));
        fs::create_dir(&dir).unwrap();
        let file = dir.join("test.ics");
        let date = Utc::now();
        let body = |title: &str| {
            format!("BEGIN:VCALENDAR\nVERSION:2.0\nBEGIN:VEVENT\nDTSTART;VALUE=DATE:{}\nSUMMARY:{title}\nEND:VEVENT\nEND:VCALENDAR",date.format("%Y%m%d"))
        };
        let local = Source::File(file.clone());
        fs::write(&file, body("Example event")).unwrap();
        let mut s = Calendar::default();
        let flag = Arc::new(AtomicBool::new(false));
        for n in 1..=2 {
            let expected = if n == 1 {
                "Example event"
            } else {
                "Updated event"
            };
            if n == 1 {
                s.pending = Some(local.clone())
            } else {
                fs::write(&file, body(expected)).unwrap();
            }
            let agenda = local.read(&flag).unwrap();
            s.cancel = Some(flag.clone());
            s.generation = n;
            assert!(s.finish(&dir, n, Ok(agenda)));
            use chrono::Datelike;
            assert_eq!(
                s.month(date.year(), date.month()).unwrap()["items"][0]["title"],
                expected
            );
        }
        s.configure(&dir, true);
        assert_eq!(s.status()["provider"], "Local iCalendar");
        assert_eq!(s.status()["minutes"], 1);
        s.disconnect(&dir).unwrap();
        assert!(!dir.join("calendar.dat").exists() && file.exists());
        fs::remove_file(file).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
