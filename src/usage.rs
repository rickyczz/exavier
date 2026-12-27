// SPDX-License-Identifier: GPL-3.0-or-later
// Rust adaptation of Vorssaint's AgentUsage/Harness readers.
// Copyright (C) 2026 Vorssaint. No session messages or credentials are saved.
mod pricing;
use chrono::{DateTime, Local, Timelike};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    env,
    fs::{self, File},
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const DAY: i64 = 86_400;
// Include a calendar boundary and allow for daylight-saving changes.
const HISTORY: i64 = 31 * DAY;
const MAX_LINE: u64 = 2_500_000;
fn now() -> i64 {
    Local::now().timestamp()
}
fn stamp(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64
}
fn timestamp(v: &Value) -> Option<i64> {
    if let Some(n) = v.as_i64() {
        return Some(if n > 100_000_000_000 { n / 1000 } else { n });
    }
    DateTime::parse_from_rfc3339(v.as_str()?)
        .ok()
        .map(|dt| dt.timestamp())
}
fn text(s: &Value) -> &str {
    s.as_str().unwrap_or_default()
}
fn safe_label(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(90).collect()
}
fn set_model(current: &mut String, field: &Value) {
    if let Some(s) = field
        .as_str()
        .filter(|v| !v.is_empty() && *v != "<synthetic>")
    {
        *current = safe_label(s);
    }
}
fn project(s: &Value) -> String {
    safe_label(
        text(s)
            .trim_end_matches(['\\', '/'])
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or(""),
    )
}
fn count(v: &Value) -> u64 {
    v.as_u64().unwrap_or_default().min(1_000_000_000_000)
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
struct Tokens {
    input: u64,
    cache: u64,
    output: u64,
    // A write is part of cache, never a second input token. Preserve the
    // detail only for local pricing so the three visible totals stay additive.
    #[serde(skip)]
    writes: u64,
    #[serde(skip)]
    long_writes: u64,
    #[serde(skip)]
    unsplit: bool,
    #[serde(skip)]
    aggregate: bool,
}
impl Tokens {
    fn total(self) -> u64 {
        self.input + self.cache + self.output
    }
    fn add(&mut self, o: Self) {
        self.input += o.input;
        self.output += o.output;
        self.cache += o.cache;
        self.writes += o.writes;
        self.long_writes += o.long_writes;
        self.unsplit |= o.unsplit;
        self.aggregate = true;
    }
    fn growth(self, prev: Self) -> Self {
        if self.total() < prev.total() {
            return Self {
                aggregate: true,
                ..self
            };
        }
        Self {
            input: self.input.saturating_sub(prev.input),
            output: self.output.saturating_sub(prev.output),
            cache: self.cache.saturating_sub(prev.cache),
            writes: self.writes.saturating_sub(prev.writes),
            long_writes: self.long_writes.saturating_sub(prev.long_writes),
            unsplit: self.unsplit || prev.unsplit,
            aggregate: true,
        }
    }
    fn codex(v: &Value) -> Self {
        let all = count(&v["input_tokens"]);
        let details = &v["input_tokens_details"];
        let hits = count(&v["cached_input_tokens"])
            .max(count(&details["cached_tokens"]))
            .min(all);
        let lifetimes = &details["cache_write_tokens_details"];
        let long = count(&lifetimes["ttl_12h_tokens"]);
        let writes = count(&details["cache_write_tokens"])
            .max(long + count(&lifetimes["ttl_30m_tokens"]))
            .min(all - hits);
        let out = count(&v["output_tokens"]);
        if all + out == 0 {
            let total = count(&v["total_tokens"]);
            return Self {
                input: total,
                unsplit: total > 0,
                ..Default::default()
            };
        }
        Self {
            input: all - hits - writes,
            cache: hits + writes,
            output: out,
            writes,
            long_writes: long.min(writes),
            ..Default::default()
        }
    }
    fn claude(v: &Value) -> Self {
        let ttl = &v["cache_creation"];
        let long = count(&ttl["ephemeral_1h_input_tokens"]);
        let writes = count(&v["cache_creation_input_tokens"])
            .max(long + count(&ttl["ephemeral_5m_input_tokens"]));
        Self {
            input: count(&v["input_tokens"]),
            cache: writes + count(&v["cache_read_input_tokens"]),
            output: count(&v["output_tokens"]),
            writes,
            long_writes: long,
            ..Default::default()
        }
    }
    fn copilot(v: &Value) -> Self {
        let field = |a: &str, b: &str| {
            v["tokenDetails"][a]["tokenCount"]
                .as_u64()
                .map(|n| n.min(1_000_000_000_000))
                .unwrap_or_else(|| count(&v["usage"][b]))
        };
        let writes = field("cache_write", "cacheWriteTokens");
        Self {
            input: field("input", "inputTokens"),
            cache: writes + field("cache_read", "cacheReadTokens"),
            output: field("output", "outputTokens"),
            writes,
            aggregate: true,
            ..Default::default()
        }
    }
}
#[derive(Clone, Default)]
struct Usage {
    at: i64,
    model: String,
    tokens: Tokens,
    cost: Option<f64>,
    estimate: Option<pricing::Estimate>,
    // OpenCode keeps many conversations in the same database. Only retain
    // an ordinal for each one. Database IDs never leave the reader.
    db_group: usize,
}
impl Usage {
    fn preferred_to(&self, other: &Self) -> bool {
        let rank = |e: &Self| {
            (
                e.tokens.total(),
                e.cost.is_some(),
                e.estimate.is_some(),
                e.at,
            )
        };
        rank(self) > rank(other)
    }
}
#[derive(Default)]
struct Session {
    id: String,
    model: String,
    project: String,
    at: i64,
    running: bool,
    finished: i64,
    precise: bool,
    total: Tokens,
    copilot: HashMap<String, Tokens>,
    limits: Option<(i64, Value)>,
    events: HashMap<String, Usage>,
}
impl Session {
    fn record(&mut self, key: String, at: i64, tokens: Tokens, cost: Option<f64>) {
        self.record_in(key, at, tokens, cost, 0);
    }
    fn record_in(
        &mut self,
        key: String,
        at: i64,
        tokens: Tokens,
        cost: Option<f64>,
        db_group: usize,
    ) {
        if tokens.total() == 0 || at < now() - HISTORY || at > now() + 300 {
            return;
        }
        let cost = cost.filter(|n| n.is_finite() && *n >= 0.);
        let estimate = if cost.is_none() {
            pricing::estimate(&self.model, tokens, at)
        } else {
            None
        };
        let evt = Usage {
            at,
            model: self.model.clone(),
            tokens,
            cost,
            estimate,
            db_group,
        };
        if self
            .events
            .get(&key)
            .is_none_or(|prev| evt.preferred_to(prev))
        {
            self.events.insert(key, evt);
        }
    }
    fn parse(&mut self, source: &str, line: &[u8], mtime: i64) {
        // Skip large tool outputs and ordinary message bodies before JSON decoding.
        if source == "Codex" {
            let head = &line[..line.len().min(220)];
            if head.windows(15).any(|w| w == b"\"response_item\"") {
                return;
            }
        }
        let Ok(v) = serde_json::from_slice::<Value>(line) else {
            return;
        };
        let typ = text(&v["type"]);
        let date = timestamp(&v["timestamp"]).or_else(|| timestamp(&v["message"]["timestamp"]));
        let at = date.unwrap_or(mtime);
        if at > now() + 300 {
            return;
        }
        self.at = self.at.max(at);
        match source {
            "Codex" => {
                let payload = &v["payload"];
                match typ {
                    "session_meta" => {
                        if !text(&payload["id"]).is_empty() {
                            self.id = safe_label(text(&payload["id"]));
                        }
                        self.project = project(&payload["cwd"]);
                    }
                    "turn_context" => {
                        set_model(&mut self.model, &payload["model"]);
                        if payload["cwd"].is_string() {
                            self.project = project(&payload["cwd"])
                        }
                    }
                    "token_usage_record" => {
                        if !payload["usage"].is_object() {
                            return;
                        }
                        if !self.precise {
                            self.events.retain(|k, _| !k.starts_with("total/"));
                            self.precise = true;
                        }
                        set_model(&mut self.model, &payload["usage"]["model"]);
                        set_model(&mut self.model, &payload["model"]);
                        let id = text(&payload["response_id"]);
                        self.record(
                            if id.is_empty() {
                                format!("r/{}/{}", self.id, text(&v["timestamp"]))
                            } else {
                                format!("r/{id}")
                            },
                            at,
                            Tokens::codex(&payload["usage"]),
                            payload["costUSD"].as_f64(),
                        )
                    }
                    "event_msg" => match text(&payload["type"]) {
                        "task_started" => self.running = true,
                        "turn_aborted" => self.running = false,
                        "task_complete" => {
                            self.running = false;
                            self.finished = at
                        }
                        "token_count" => {
                            let limits = &payload["rate_limits"];
                            if matches!(text(&limits["limit_id"]), "" | "codex" | "codex-main") {
                                let rows=["primary","secondary"].iter().filter_map(|key|{
                                    let w=&limits[*key];
                                    let percent=w["used_percent"].as_f64()?;
                                    Some(json!({"used":percent.clamp(0.,100.),"minutes":count(&w["window_minutes"]),
                                        "reset":timestamp(&w["resets_at"])}))
                                }).collect::<Vec<_>>();
                                if !rows.is_empty() {
                                    self.limits = Some((
                                        at,
                                        json!({"plan":safe_label(text(&limits["plan_type"])),"windows":rows,"observed":at}),
                                    ))
                                }
                            }
                            if !self.precise {
                                let info = &payload["info"];
                                set_model(&mut self.model, &info["model"]);
                                let current = Tokens::codex(&info["total_token_usage"]);
                                if current.total() > self.total.total() {
                                    let last = Tokens::codex(&info["last_token_usage"]);
                                    let delta = if last.total() > 0 {
                                        last
                                    } else {
                                        current.growth(self.total)
                                    };
                                    self.record(
                                        format!("total/{}/{}", self.id, current.total()),
                                        at,
                                        delta,
                                        None,
                                    );
                                }
                                if current.total() > 0 {
                                    self.total = current;
                                }
                            }
                        }
                        _ => (),
                    },
                    _ => (),
                }
            }
            "Claude" | "Cursor" => {
                let msg = &v["message"];
                let role = if v["role"].is_string() {
                    text(&v["role"])
                } else {
                    typ
                };
                if v["cwd"].is_string() {
                    self.project = project(&v["cwd"])
                }
                if role == "user" {
                    self.running = true;
                    return;
                }
                if role != "assistant" && text(&msg["role"]) != "assistant" {
                    return;
                }
                if !text(&v["sessionId"]).is_empty() {
                    self.id = safe_label(text(&v["sessionId"]));
                }
                self.model.clear();
                set_model(&mut self.model, &v["model"]);
                set_model(&mut self.model, &msg["modelInfo"]["modelId"]);
                set_model(&mut self.model, &msg["model"]);
                self.running = matches!(text(&msg["stop_reason"]), "tool_use" | "pause_turn");
                if !self.running {
                    self.finished = at
                }
                let usage = &msg["usage"];
                let Some(id) = msg["id"]
                    .as_str()
                    .or_else(|| usage["message_id"].as_str())
                    .filter(|s| !s.is_empty())
                else {
                    return;
                };
                if let Some(at) = date {
                    self.record(
                        safe_label(id),
                        at,
                        if usage["input_tokens_details"].is_object()
                            || usage["cached_input_tokens"].is_number()
                        {
                            Tokens::codex(usage)
                        } else {
                            Tokens::claude(usage)
                        },
                        v["costUSD"].as_f64().or_else(|| msg["costUSD"].as_f64()),
                    );
                }
            }
            "Copilot" => {
                let data = &v["data"];
                for f in ["selectedModel", "newModel", "model"] {
                    set_model(&mut self.model, &data[f]);
                }
                match typ {
                    "user.message" | "assistant.turn_start" => self.running = true,
                    "assistant.turn_end" | "session.idle" | "session.shutdown" => {
                        self.running = false;
                        self.finished = at
                    }
                    _ => (),
                }
                if let Some(rows) = data["modelMetrics"].as_object() {
                    for (name, row) in rows {
                        let t = Tokens::copilot(row);
                        let previous = self.copilot.insert(name.clone(), t).unwrap_or_default();
                        self.model = safe_label(name);
                        self.record(
                            format!("{}/{}/{}", self.id, name, t.total()),
                            at,
                            t.growth(previous),
                            None,
                        );
                    }
                }
            }
            _ => (),
        }
    }
}

#[derive(Default)]
struct Cursor {
    length: u64,
    stamp: Option<SystemTime>,
    offset: u64,
    session: Session,
}
impl Cursor {
    fn read(&mut self, path: &Path, provider: &str) -> std::io::Result<()> {
        let mut f = File::open(path)?;
        let meta = f.metadata()?;
        let changed = meta.modified()?;
        let len = meta.len();
        if self.length == len && self.stamp == Some(changed) {
            return Ok(());
        }
        if len <= self.length || self.offset == 0 {
            self.session = Session::default();
            self.offset = 0;
            // Separate transcripts in the same project are separate sessions.
            // Explicit session metadata takes precedence over this file fallback.
            self.session.id = if provider == "Copilot" {
                path.parent().and_then(Path::file_name)
            } else {
                path.file_stem()
            }
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        }
        f.seek(SeekFrom::Start(self.offset))?;
        let mut r = BufReader::with_capacity(64 * 1024, f.take(len - self.offset));
        let mut line = Vec::new();
        loop {
            line.clear();
            let start = self.offset;
            let n = r.by_ref().take(MAX_LINE + 1).read_until(b'\n', &mut line)?;
            if n == 0 {
                break;
            }
            self.offset += n as u64;
            if n as u64 > MAX_LINE {
                if line.last() != Some(&b'\n') {
                    self.offset += r.skip_until(b'\n')? as u64;
                }
                continue;
            }
            if line.last() != Some(&b'\n') {
                // A writer may be mid-record. Re-read the tail after the next append.
                self.offset = start;
                if serde_json::from_slice::<Value>(&line).is_err() {
                    break;
                }
            }
            self.session.parse(provider, &line, stamp(changed));
            if line.last() != Some(&b'\n') {
                break;
            }
        }
        self.length = len;
        self.stamp = Some(changed);
        Ok(())
    }
}
fn walk(folder: &Path, provider: &str, depth: u8, out: &mut Vec<(i64, PathBuf)>) {
    if depth == 0 || out.len() > 10_000 {
        return;
    }
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let p = entry.path();
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            walk(&p, provider, depth - 1, out);
            continue;
        }
        if !kind.is_file() || p.extension().is_none_or(|ext| ext != "jsonl") {
            continue;
        }
        if provider == "Cursor" && !p.components().any(|s| s.as_os_str() == "agent-transcripts") {
            continue;
        }
        if provider == "Copilot" && entry.file_name() != "events.jsonl" {
            continue;
        }
        if let Ok(time) = entry.metadata().and_then(|m| m.modified()) {
            let t = stamp(time);
            if t >= now() - HISTORY {
                out.push((t, p))
            }
        }
    }
}
fn open_code(path: &Path) -> rusqlite::Result<Session> {
    let db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    db.busy_timeout(std::time::Duration::from_millis(120))?;
    db.execute_batch("PRAGMA query_only=ON; PRAGMA trusted_schema=OFF;")?;
    let mut sess = Session::default();
    // Project just the counters. OpenCode messages may also contain source code.
    let v2 = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE name='session_v2' AND type='table')",
        [],
        |r| r.get::<_, bool>(0),
    )?;
    let (table, role) = if v2 {
        ("session_message", "type")
    } else {
        ("message", "json_extract(data,'$.role')")
    };
    {
        let mut groups = HashMap::<String, usize>::new();
        let columns = db.prepare(&format!("SELECT * FROM {table} LIMIT 0"))?;
        let conversation = if columns.column_names().any(|name| name == "session_id") {
            "coalesce(session_id, json_extract(data,'$.sessionID'))"
        } else {
            "json_extract(data,'$.sessionID')"
        };
        let query=format!("SELECT id, time_updated, json_extract(data,'$.modelID'),json_extract(data,'$.tokens.input'),
            json_extract(data,'$.tokens.output'),json_extract(data,'$.tokens.cache.read'),json_extract(data,'$.tokens.cache.write'),
            json_extract(data,'$.tokens.reasoning'),json_extract(data,'$.cost'),json_extract(data,'$.time.completed'), {conversation}
            FROM {table} WHERE time_updated>=?1 AND json_valid(data) AND {role}='assistant'
            ORDER BY time_updated DESC LIMIT 60000");
        let mut st = db.prepare(&query)?;
        let mut rows = st.query([(now() - HISTORY) * 1000])?;
        while let Some(row) = rows.next()? {
            let at: i64 = row.get::<_, i64>(1)? / 1000;
            if at >= sess.at {
                sess.at = at;
                sess.running = row.get::<_, i64>(9).is_err();
                if !sess.running {
                    sess.finished = at
                }
            }
            let n = |i: usize| {
                row.get::<_, i64>(i)
                    .unwrap_or_default()
                    .clamp(0, 1_000_000_000_000) as u64
            };
            let tok = Tokens {
                input: n(3),
                output: n(4) + n(7),
                cache: n(5) + n(6),
                writes: n(6),
                ..Default::default()
            };
            sess.model = safe_label(&row.get::<_, String>(2).unwrap_or_default());
            let group = match row.get::<_, String>(10) {
                Ok(id) if !id.is_empty() => {
                    let next = groups.len() + 1;
                    *groups.entry(id).or_insert(next)
                }
                _ => 0,
            };
            sess.record_in(row.get(0)?, at, tok, row.get::<_, f64>(8).ok(), group);
        }
    }
    Ok(sess)
}

#[derive(Default)]
struct Breakdown<'a> {
    totals: Tokens,
    models: BTreeMap<&'a str, u64>,
    records: u64,
    cost: f64,
    priced: u64,
    estimate: pricing::Estimate,
    estimated: u64,
}
impl<'a> Breakdown<'a> {
    fn add(&mut self, event: &'a Usage) {
        self.totals.add(event.tokens);
        if !event.model.is_empty() {
            *self.models.entry(&event.model).or_default() += event.tokens.total();
        }
        if let Some(price) = event.cost {
            self.cost += price;
            self.priced += 1;
        } else if let Some(estimate) = event.estimate {
            self.estimate.add(estimate);
            self.estimated += 1;
        }
        self.records += 1;
    }
    fn value(&self, series: &[u64]) -> Value {
        json!({"totals":self.totals,"models":self.models,"records":self.records,
            "cost":(self.priced>0).then_some(self.cost),"partialCost":self.priced<self.records,
            "reportedRecords":self.priced, "estimatedRecords":self.estimated,
            "estimate":self.estimate,"series":series})
    }
}
#[derive(Default)]
struct DaySession<'a> {
    first: i64,
    last: i64,
    usage: Breakdown<'a>,
    ungrouped: bool,
}
impl<'a> DaySession<'a> {
    fn add(&mut self, event: &'a Usage) {
        if self.first == 0 || event.at < self.first {
            self.first = event.at;
        }
        self.last = self.last.max(event.at);
        self.usage.add(event);
    }
    fn value(&self) -> Value {
        let u = &self.usage;
        json!({
            "first": self.first, "last": self.last, "ungrouped": self.ungrouped,
            "records": u.records, "totals": u.totals, "estimate": u.estimate,
            "cost": (u.priced > 0).then_some(u.cost),
            "reportedRecords": u.priced, "estimatedRecords": u.estimated
        })
    }
}
fn summary<'a>(
    source: &str,
    sessions: impl Iterator<Item = &'a Session>,
    files: usize,
    issue: bool,
) -> Value {
    let today = Local::now().date_naive();
    let mut seen = HashMap::<&str, (&Usage, usize)>::new();
    let mut ordinals = HashMap::<&str, usize>::new();
    let mut latest = 0;
    let mut completed = 0;
    let mut last_model = "";
    let mut last_project = "";
    let mut limits = &Value::Null;
    let mut observed = 0;
    let mut running = false;
    let mut active = Vec::new();
    for (index, s) in sessions.enumerate() {
        let group = if s.id.is_empty() {
            index
        } else {
            *ordinals.entry(&s.id).or_insert(index)
        };
        if s.at >= latest {
            latest = s.at;
            last_model = &s.model;
            last_project = &s.project;
        }
        if s.running && s.at >= now() - 1800 {
            running = true;
            active.push(json!({"model":s.model,"project":s.project,"updated":s.at}));
        }
        completed = completed.max(s.finished);
        if let Some((t, v)) = &s.limits {
            if *t > observed {
                limits = v;
                observed = *t;
            }
        }
        for (id, event) in &s.events {
            if seen
                .get(id.as_str())
                .is_none_or(|(old, _)| event.preferred_to(old))
            {
                seen.insert(id, (event, group));
            }
        }
    }
    active.sort_by_key(|row| std::cmp::Reverse(row["updated"].as_i64().unwrap_or(0)));
    let tracking = active.len();
    active.truncate(6);
    let mut day = Breakdown::default();
    let mut week = Breakdown::default();
    let mut month = Breakdown::default();
    let mut hours = [0u64; 24];
    let mut days = [0u64; 30];
    let mut latest_usage = 0;
    let mut groups = BTreeMap::<(usize, usize), DaySession>::new();
    for &(evt, group) in seen.values() {
        let Some(dt) = DateTime::from_timestamp(evt.at, 0) else {
            continue;
        };
        let local = dt.with_timezone(&Local);
        let age = (today - local.date_naive()).num_days();
        if !(0..30).contains(&age) {
            continue;
        }
        month.add(evt);
        days[29 - age as usize] += evt.tokens.total();
        if age < 7 {
            week.add(evt)
        }
        if age == 0 {
            day.add(evt);
            let session = groups.entry((group, evt.db_group)).or_default();
            session.ungrouped = source == "OpenCode" && evt.db_group == 0;
            session.add(evt);
            hours[local.hour() as usize] += evt.tokens.total();
        }
        if !evt.model.is_empty() && evt.at > latest_usage {
            last_model = &evt.model;
            latest_usage = evt.at;
        }
    }
    let mut groups: Vec<_> = groups.into_values().collect();
    groups.sort_by_key(|g| std::cmp::Reverse((g.last, g.first)));
    let mut daily = day.value(&hours);
    daily["sessionCount"] = json!(groups.len());
    // Bound the WebView payload independently of the per-provider scan cap.
    daily["sessions"] = Value::Array(groups.iter().take(250).map(DaySession::value).collect());
    json!({"provider":source,"sessions":active,"tracking":tracking,"files":files,"issue":issue,
           "today":day.totals,"week":week.totals,"days":days[23..],"models":week.models,
           "daily":daily,"monthly":month.value(&days),
           "records":week.records,"cost":(week.priced>0).then_some(week.cost),"partialCost":week.priced<week.records,
           "reportedRecords":week.priced, "estimatedRecords":week.estimated,"estimate":week.estimate,"model":last_model,
           "project":last_project,"updated":latest,"running":running,"completed":completed,"limits":limits})
}
pub fn valid_source(source: &str, path: &Path) -> bool {
    let name = path.to_string_lossy();
    if !path.is_absolute()
        || name.starts_with('\\')
        || name.len() > 2048
        || name.matches(':').count() != 1
    {
        return false;
    }
    let ext = path
        .extension()
        .and_then(|x| x.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match source {
        "OpenCode" => matches!(ext.as_str(), "sqlite" | "db" | "sqlite3"),
        "Claude" | "Codex" | "Cursor" | "Copilot" => ext == "jsonl",
        _ => false,
    }
}
#[derive(Default)]
pub struct Reader {
    files: HashMap<PathBuf, Cursor>,
    db: Option<(i64, u64, Session)>,
}
impl Reader {
    pub fn scan(
        &mut self,
        providers: &BTreeSet<String>,
        sources: &BTreeMap<String, PathBuf>,
        show_projects: bool,
    ) -> Value {
        let Some(home) = env::var_os("USERPROFILE").map(PathBuf::from) else {
            return json!([]);
        };
        let root = |k: &str, default: &str| {
            env::var_os(k)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(default))
        };
        let mut result = vec![];
        let mut live = HashSet::new();
        for (src, dir) in [
            ("Codex", root("CODEX_HOME", ".codex").join("sessions")),
            (
                "Claude",
                root("CLAUDE_CONFIG_DIR", ".claude").join("projects"),
            ),
            (
                "OpenCode",
                root("XDG_DATA_HOME", ".local/share").join("opencode/opencode.db"),
            ),
            (
                "Copilot",
                root("COPILOT_HOME", ".copilot").join("session-state"),
            ),
            ("Cursor", home.join(".cursor/projects")),
        ] {
            if !providers.contains(src) {
                continue;
            }
            let custom = sources.get(src).filter(|f| valid_source(src, f));
            let dir = custom.cloned().unwrap_or(dir);
            if src == "OpenCode" {
                let mut issue = false;
                if let Ok(meta) = dir.metadata() {
                    let mut wal_name = dir.as_os_str().to_owned();
                    wal_name.push("-wal");
                    let wal = PathBuf::from(wal_name).metadata().ok();
                    let t = meta.modified().ok().map(stamp).unwrap_or(0).max(
                        wal.as_ref()
                            .and_then(|w| w.modified().ok())
                            .map(stamp)
                            .unwrap_or(0),
                    );
                    let len = meta.len() + wal.map_or(0, |w| w.len());
                    if self.db.as_ref().is_none_or(|d| (d.0, d.1) != (t, len)) {
                        match open_code(&dir) {
                            Ok(s) => self.db = Some((t, len, s)),
                            Err(_) => {
                                self.db = None;
                                issue = true
                            }
                        }
                    }
                } else {
                    self.db = None;
                    issue = custom.is_some()
                }
                result.push(summary(
                    src,
                    self.db.iter().map(|d| &d.2),
                    usize::from(self.db.is_some()),
                    issue,
                ));
                continue;
            }
            let mut paths = vec![];
            if custom.is_some() {
                if dir.is_file() {
                    paths.push((now(), dir.clone()));
                }
            } else {
                walk(&dir, src, 8, &mut paths);
            }
            paths.sort_unstable_by_key(|v| std::cmp::Reverse(v.0));
            let mut issue = paths.len() > 1000 || (custom.is_some() && paths.is_empty());
            paths.truncate(1000);
            for (_, path) in &paths {
                live.insert(path.clone());
                if self
                    .files
                    .entry(path.clone())
                    .or_default()
                    .read(path, src)
                    .is_err()
                {
                    issue = true
                }
            }
            result.push(summary(
                src,
                paths
                    .iter()
                    .filter_map(|(_, path)| self.files.get(path).map(|f| &f.session)),
                paths.len(),
                issue,
            ));
        }
        if !providers.contains("OpenCode") {
            self.db = None
        }
        self.files.retain(|p, _| live.contains(p));
        if !show_projects {
            for row in &mut result {
                row["project"] = json!("");
                if let Some(sessions) = row["sessions"].as_array_mut() {
                    for session in sessions {
                        session["project"] = json!("")
                    }
                }
            }
        }
        Value::Array(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn push(s: &mut Session, source: &str, mut v: Value) {
        v["timestamp"] = json!(Local::now().to_rfc3339());
        s.parse(source, &serde_json::to_vec(&v).unwrap(), now())
    }
    fn report(s: &Session) -> Value {
        summary("Provider", [s].into_iter(), 1, false)
    }
    #[test]
    fn period_boundaries_use_local_dates_and_scoped_costs() {
        let mut s = Session::default();
        for days_ago in [0, 6, 7, 29, 30] {
            let day = Local::now().date_naive() - chrono::Days::new(days_ago);
            let at = if days_ago == 0 {
                now()
            } else {
                day.and_hms_opt(12, 0, 0)
                    .unwrap()
                    .and_local_timezone(Local)
                    .unwrap()
                    .timestamp()
            };
            s.model = format!("model-{days_ago}");
            s.record(
                days_ago.to_string(),
                at,
                Tokens {
                    input: 25,
                    ..Tokens::default()
                },
                (days_ago < 7).then_some(0.5),
            );
        }
        let v = report(&s);
        assert_eq!(v["daily"]["totals"]["input"], 25);
        assert_eq!(v["daily"]["records"], 1);
        assert_eq!(v["daily"]["cost"], 0.5);
        assert_eq!(v["week"]["input"], 50);
        assert_eq!(v["cost"], 1.0);
        assert_eq!(v["partialCost"], false);
        assert_eq!(v["monthly"]["totals"]["input"], 100);
        assert_eq!(v["monthly"]["models"]["model-29"], 25);
        assert_eq!(v["monthly"]["partialCost"], true);
        assert_eq!(v["monthly"]["series"][0], 25);
        assert_eq!(v["monthly"]["series"][29], 25);
    }
    #[test]
    fn daily_sessions_reconcile_without_exposing_identifiers() {
        let today = Local::now().date_naive();
        let prev = (today - chrono::Days::new(1))
            .and_hms_opt(12, 0, 0)
            .unwrap()
            .and_local_timezone(Local)
            .unwrap()
            .timestamp();
        let this_day = now();
        let make = |id: &str| Session {
            id: id.into(),
            model: "gpt-5.4".into(),
            ..Default::default()
        };
        let mut first = make("private-session-one");
        let mut continuation = make("private-session-one");
        let mut second = make("private-session-two");
        let t = Tokens {
            input: 1000,
            cache: 100,
            output: 200,
            ..Default::default()
        };
        first.record("yesterday".into(), prev, t, Some(1.));
        first.record("same".into(), this_day, t, None);
        continuation.record("same".into(), this_day, t, Some(0.3));
        continuation.record("another".into(), this_day, t, None);
        second.model = "unpriced".into();
        second.record("other".into(), this_day, t, None);
        let r = summary(
            "Codex",
            [&first, &continuation, &second].into_iter(),
            3,
            false,
        );
        let day = &r["daily"];
        assert_eq!(day["sessionCount"], 2);
        assert_eq!(day["records"], 3);
        assert_eq!(r["records"], 4);
        assert_eq!(day["cost"], 0.3);
        let sessions = day["sessions"].as_array().unwrap();
        assert_eq!(sessions.len(), 2);
        for s in sessions {
            assert_eq!(s["first"], this_day);
            assert_eq!(s["last"], this_day);
        }
        for key in ["input", "cache", "output"] {
            let sum: u64 = sessions
                .iter()
                .map(|s| s["totals"][key].as_u64().unwrap())
                .sum();
            assert_eq!(day["totals"][key], sum);
        }
        assert_eq!(sessions[0]["records"], 2);
        assert_eq!(sessions[0]["cost"], day["cost"]);
        assert_eq!(sessions[0]["estimate"], day["estimate"]);
        assert_eq!(sessions[1]["estimatedRecords"], 0);
        assert_eq!(sessions[1]["reportedRecords"], 0);
        assert!(!r.to_string().contains("private-session"));
    }
    #[test]
    fn database_sessions_use_separate_counters() {
        let path = env::temp_dir().join(format!("exavier-day-groups-{}.db", std::process::id()));
        let db = Connection::open(&path).unwrap();
        db.execute_batch(
            "CREATE TABLE message(id TEXT, session_id TEXT, time_updated INTEGER, data TEXT);",
        )
        .unwrap();
        for (i, id) in [Some("private-A"), Some("private-B"), None, None]
            .iter()
            .enumerate()
        {
            let v = json!({"role":"assistant","tokens":{"input":1000,"output":100},"modelID":"gpt-5.4",
                "sessionID": if i == 2 { Some("private-A") } else {None}});
            db.execute(
                "INSERT INTO message VALUES (?1,?2,?3,?4)",
                rusqlite::params![i.to_string(), id, now() * 1000, v.to_string()],
            )
            .unwrap();
        }
        drop(db);
        let s = open_code(&path).unwrap();
        let r = summary("OpenCode", [&s].into_iter(), 1, false);
        fs::remove_file(path).unwrap();
        let day = &r["daily"];
        assert_eq!(day["sessionCount"], 3);
        assert_eq!(day["estimatedRecords"], 4);
        let rows = day["sessions"].as_array().unwrap();
        assert_eq!(
            rows.iter().filter(|row| row["ungrouped"] == true).count(),
            1
        );
        assert_eq!(rows.iter().filter(|row| row["records"] == 2).count(), 1);
        assert!(!r.to_string().contains("private-"));
    }
    #[test]
    fn cost_prefers_reported_values_and_preserves_unknowns() {
        let mut s = Session::default();
        // The same response can be copied or enriched after its first report.
        let event = json!({"type":"token_usage_record","payload":{"response_id":"a","model":"gpt-5.4",
            "usage":{"input_tokens":100000,"cached_input_tokens":20000,"output_tokens":10000}}});
        push(&mut s, "Codex", event.clone());
        assert_eq!(report(&s)["estimate"]["input"], 0.2);
        assert_eq!(report(&s)["estimate"]["read"], 0.005);
        assert_eq!(report(&s)["estimate"]["output"], 0.15);
        let mut priced = event.clone();
        priced["payload"]["costUSD"] = json!(0.0);
        push(&mut s, "Codex", priced);
        push(&mut s, "Codex", event.clone());
        let mut unknown = event.clone();
        unknown["payload"]["response_id"] = json!("b");
        unknown["payload"]["model"] = json!("new-model");
        push(&mut s, "Codex", unknown);
        let mut estimated = event;
        estimated["payload"]["response_id"] = json!("c");
        push(&mut s, "Codex", estimated);
        let report = summary("Codex", [&s, &s].into_iter(), 2, false);
        for row in [&report["daily"], &report, &report["monthly"]] {
            assert_eq!(row["records"], 3);
            assert_eq!(row["cost"], 0.);
            assert_eq!(row["reportedRecords"], 1);
            assert_eq!(row["estimatedRecords"], 1);
            assert_eq!(row["estimate"]["input"], 0.2);
            assert_eq!(row["estimate"]["output"], 0.15);
        }
    }
    #[test]
    fn cache_writes_are_neither_double_counted_nor_priced_as_reads() {
        let mut s = Session::default();
        push(
            &mut s,
            "Codex",
            json!({"type":"token_usage_record","payload":{
            "model":"gpt-6.3-astra","response_id":"mix","usage":{"input_tokens":12000,"output_tokens":500,
            "input_tokens_details":{"cached_tokens":4000,"cache_write_tokens":7000,
            "cache_write_tokens_details":{"ttl_30m_tokens":6000,"ttl_12h_tokens":1000}}}}}),
        );
        let r = report(&s);
        assert_eq!(r["today"], json!({"input":1000,"cache":11000,"output":500}));
        assert_eq!(
            r["estimate"],
            json!({"input":0.008,"read":0.0016,"write":0.08,"output":0.02})
        );
        let mut c = Session::default();
        push(
            &mut c,
            "Claude",
            json!({"type":"assistant","message":{
            "model":"claude-sonnet-4-6","id":"mix","usage":{"input_tokens":10000,"output_tokens":1000,
            "cache_creation_input_tokens":5000,"cache_read_input_tokens":20000,
            "cache_creation":{"ephemeral_5m_input_tokens":4000,"ephemeral_1h_input_tokens":1000}}}}),
        );
        let r = report(&c);
        assert_eq!(
            r["today"],
            json!({"input":10000,"cache":25000,"output":1000})
        );
        assert_eq!(
            r["estimate"],
            json!({"input":0.03,"read":0.006,"write":0.021,"output":0.015})
        );
    }
    #[test]
    fn cost_estimates_use_each_model_and_calendar_period() {
        let mut s = Session::default();
        for (age, model) in [
            (0, "gpt-5.4"),
            (4, "claude-haiku-4-5"),
            (8, "gpt-5.3-codex"),
            (30, "gpt-5.5"),
        ] {
            let date = Local::now().date_naive() - chrono::Days::new(age);
            let at = if age == 0 {
                now()
            } else {
                date.and_hms_opt(12, 0, 0)
                    .unwrap()
                    .and_local_timezone(Local)
                    .unwrap()
                    .timestamp()
            };
            s.model = model.into();
            s.record(
                age.to_string(),
                at,
                Tokens {
                    input: 100_000,
                    ..Default::default()
                },
                None,
            );
        }
        let v = report(&s);
        assert_eq!(v["daily"]["estimatedRecords"], 1);
        assert_eq!(v["daily"]["estimate"]["input"], 0.25);
        assert_eq!(v["estimatedRecords"], 2);
        assert_eq!(v["estimate"]["input"], 0.35);
        assert_eq!(v["monthly"]["estimatedRecords"], 3);
        assert!((v["monthly"]["estimate"]["input"].as_f64().unwrap() - 0.525).abs() < 1e-9);
    }
    #[test]
    fn cursor_and_copilot_use_per_model_usage() {
        let mut c = Session::default();
        push(
            &mut c,
            "Cursor",
            json!({"role":"assistant","message":{"modelInfo":{"modelId":"openai/gpt-5.4-mini"},
            "id":"x","usage":{"input_tokens":3000,"cached_input_tokens":2000,"output_tokens":4000}}}),
        );
        let r = report(&c);
        assert_eq!(r["estimate"]["input"], 0.00075);
        assert_eq!(r["estimate"]["read"], 0.00015);
        assert_eq!(r["estimate"]["output"], 0.018);
        let mut copilot = Session::default();
        push(
            &mut copilot,
            "Copilot",
            json!({"type":"session.shutdown","data":{"modelMetrics":{
            "gpt-5.4":{"usage":{"inputTokens":400000,"outputTokens":10000}},
            "custom-model":{"usage":{"inputTokens":57000}}}}}),
        );
        let v = report(&copilot);
        assert_eq!(v["records"], 2);
        assert_eq!(v["estimatedRecords"], 1);
        assert_eq!(v["estimate"]["input"], 1.);
    }
    #[test]
    fn codex_deduplicates_limit_only_events() {
        let mut s = Session::default();
        let line = json!({"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":110,"cached_input_tokens":40,"output_tokens":9}},"rate_limits":{"plan_type":"test","primary":{"used_percent":14.5,"window_minutes":300}}}});
        push(&mut s, "Codex", line.clone());
        push(&mut s, "Codex", line);
        let v = report(&s);
        assert_eq!(v["today"], json!({"input":70,"output":9,"cache":40}));
        assert_eq!(v["limits"]["windows"][0]["used"], 14.5);
        push(
            &mut s,
            "Codex",
            json!({"type":"token_usage_record","payload":{"response_id":"abc","usage":{"input_tokens":211,"output_tokens":13}}}),
        );
        assert_eq!(report(&s)["today"]["input"], 211);
        push(
            &mut s,
            "Codex",
            json!({"type":"event_msg","payload":{"type":"task_started"}}),
        );
        assert!(s.running);
        push(
            &mut s,
            "Codex",
            json!({"type":"event_msg","payload":{"type":"task_complete"}}),
        );
        assert!(!s.running);
    }
    #[test]
    fn assistant_updates_are_not_double_counted_or_saved() {
        for src in ["Claude", "Cursor"] {
            let mut s = Session::default();
            for n in [2, 7, 4] {
                push(
                    &mut s,
                    src,
                    json!({"type":"assistant","message":{"id":"01","model":"A","content":"secret body","usage":{"input_tokens":12,"output_tokens":n,"cache_read_input_tokens":2}}}),
                );
            }
            let v = summary(src, [&s, &s].into_iter(), 2, false);
            assert_eq!(v["records"], 1);
            assert_eq!(v["today"]["output"], 7);
            assert!(!v.to_string().contains("secret body"));
        }
    }
    #[test]
    fn copilot_shutdown_counters_are_cumulative() {
        let mut s = Session::default();
        for n in [100, 105, 105] {
            push(
                &mut s,
                "Copilot",
                json!({"type":"session.shutdown","data":{"modelMetrics":{"z":{"usage":{"inputTokens":n,"outputTokens":15}}}}}),
            )
        }
        let v = report(&s);
        assert_eq!(v["today"]["input"], 105);
        assert_eq!(v["today"]["output"], 15);
    }
    #[test]
    fn opencode_both_database_layouts() {
        for v2 in [false, true] {
            let p = env::temp_dir().join(format!("exavier-fixture-{}-{v2}.db", std::process::id()));
            let db = Connection::open(&p).unwrap();
            let (table, extra) = if v2 {
                db.execute_batch("CREATE TABLE session_v2(id TEXT)")
                    .unwrap();
                ("session_message", "type TEXT,")
            } else {
                ("message", "")
            };
            db.execute_batch(&format!(
                "CREATE TABLE {table}(id TEXT,{extra}time_updated INTEGER,data TEXT);"
            ))
            .unwrap();
            let extra = if v2 { "'assistant'," } else { "" };
            db.execute(&format!("INSERT INTO {table} VALUES ('id',{extra}?1,?2)"),rusqlite::params![now()*1000,json!({"role":"assistant","tokens":{"input":200,"reasoning":10,"output":20,"cache":{"read":80}},"cost":0.35}).to_string()]).unwrap();
            drop(db);
            let v = report(&open_code(&p).unwrap());
            assert_eq!(v["today"]["output"], 30);
            assert_eq!(v["cost"], 0.35);
            assert_eq!(v["today"]["cache"], 80);
            fs::remove_file(p).unwrap();
        }
    }
    #[test]
    fn opencode_session_id_column_and_json_fallback() {
        let path = env::temp_dir().join(format!(
            "exavier-session-id-fixture-{}.db",
            std::process::id()
        ));
        let db = Connection::open(&path).unwrap();
        db.execute_batch(
            "CREATE TABLE message(id TEXT,session_id TEXT,time_updated INTEGER,data TEXT)",
        )
        .unwrap();
        for (id, session) in [
            ("a", Some("column-demo")),
            ("b", Some("column-demo")),
            ("c", None),
        ] {
            let data = json!({"role":"assistant","sessionID":"fallback-demo","tokens":{"input":10,"output":2}});
            db.execute(
                "INSERT INTO message VALUES (?1,?2,?3,?4)",
                rusqlite::params![id, session, now() * 1000, data.to_string()],
            )
            .unwrap();
        }
        drop(db);
        let before = fs::read(&path).unwrap();
        let session = open_code(&path).unwrap();
        assert_eq!(session.events["a"].db_group, session.events["b"].db_group);
        assert_ne!(session.events["b"].db_group, session.events["c"].db_group);
        assert_eq!(session.events["c"].tokens.output, 2);
        assert_eq!(fs::read(&path).unwrap(), before);
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn custom_sources_are_local_and_redacted() {
        let p = env::temp_dir().join(format!(
            "exavier-private-fixture-{}.jsonl",
            std::process::id()
        ));
        assert!(valid_source("Codex", &p) && !valid_source("OpenCode", &p));
        assert!(!valid_source(
            "Claude",
            Path::new(r"\\example\remote\log.jsonl")
        ));
        let examples = [
            json!({"type":"session_meta","payload":{"id":"demo","cwd":"C:/Users/Example/project-not-shared"}}),
            json!({"type":"event_msg","payload":{"type":"task_started"}}),
            json!({"type":"turn_context","payload":{"model":"Demo"}}),
            json!({"type":"response_item","payload":{"text":"must not be retained"}}),
            json!({"type":"token_usage_record","payload":{"response_id":"response","usage":{"input_tokens":75,"output_tokens":8}}}),
        ];
        fs::write(
            &p,
            examples
                .iter()
                .map(|v| format!("{v}\n"))
                .collect::<String>(),
        )
        .unwrap();
        let sources = BTreeMap::from([("Codex".into(), p.clone())]);
        let providers = BTreeSet::from(["Codex".into()]);
        let mut reader = Reader::default();
        let hidden = reader.scan(&providers, &sources, false);
        assert_eq!(hidden[0]["today"]["input"], 75);
        assert_eq!(hidden[0]["sessions"][0]["model"], "Demo");
        assert_eq!(hidden[0]["tracking"], 1);
        assert!(
            !hidden.to_string().contains("project-not-shared")
                && !hidden.to_string().contains("must not be retained")
        );
        let visible = reader.scan(&providers, &sources, true);
        assert_eq!(visible[0]["project"], "project-not-shared");
        assert!(!visible.to_string().contains("C:/Users"));
        fs::remove_file(p).unwrap();
    }
    #[test]
    fn simultaneous_tasks_track_completions() {
        let mut a = Session::default();
        let mut b = Session::default();
        for s in [&mut a, &mut b] {
            push(
                s,
                "Codex",
                json!({"type":"event_msg","payload":{"type":"task_started"}}),
            );
        }
        assert_eq!(
            summary("Codex", [&a, &b].into_iter(), 2, false)["tracking"],
            2
        );
        push(
            &mut a,
            "Codex",
            json!({"type":"event_msg","payload":{"type":"task_complete"}}),
        );
        assert_eq!(
            summary("Codex", [&a, &b].into_iter(), 2, false)["tracking"],
            1
        );
    }
    #[test]
    fn incomplete_line_then_append_then_truncation() {
        use std::io::Write;
        let p = env::temp_dir().join(format!("exavier-append-{}.jsonl", std::process::id()));
        let mut c = Cursor::default();
        fs::write(&p, b"{\"type\":\"event_msg\",").unwrap();
        c.read(&p, "Codex").unwrap();
        assert!(!c.session.running);
        let mut f = fs::OpenOptions::new().append(true).open(&p).unwrap();
        f.write_all(b"\"payload\":{\"type\":\"task_started\"}}\n")
            .unwrap();
        drop(f);
        c.read(&p, "Codex").unwrap();
        assert!(c.session.running);
        fs::write(&p, b"{}\n").unwrap();
        c.read(&p, "Codex").unwrap();
        assert!(!c.session.running);
        fs::remove_file(p).unwrap();
    }
}
