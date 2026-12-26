// SPDX-License-Identifier: GPL-3.0-or-later
//! Read only the fields used by the month grid. Never evaluate reminders,
//! retrieve attachments or follow URLs contained in an event.
use anyhow::{ensure, Context, Result};
use chrono::{
    DateTime, Datelike, Duration, Local, NaiveDate, NaiveDateTime, TimeZone, Timelike, Utc,
};
use rrule::{RRule, RRuleSet, Tz, Unvalidated};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    time::{Duration as Timeout, Instant},
};

pub const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_EVENTS: usize = 24_000;
const MAX_ITEMS: usize = 12_000;

#[derive(Debug, Serialize)]
pub struct Occurrence {
    start: String,
    end: String,
    time: String,
    until: String,
    title: String,
    location: String,
}

#[derive(Default, Debug)]
pub struct Agenda {
    items: Vec<Occurrence>,
    from: String,
    to: String,
    pub skipped: usize,
}
impl Agenda {
    pub fn month(&self, year: i32, month: u32) -> Result<Value> {
        ensure!(
            (1900..=2200).contains(&year) && (1..=12).contains(&month),
            "Choose a valid calendar month."
        );
        let first = NaiveDate::from_ymd_opt(year, month, 1).unwrap();
        let last = first.checked_add_months(chrono::Months::new(1)).unwrap() - Duration::days(1);
        let (lo, hi) = (first.to_string(), last.to_string());
        let mut items = self
            .items
            .iter()
            .filter(|item| item.start <= hi && item.end >= lo);
        let visible = items.by_ref().take(600).collect::<Vec<_>>();
        Ok(
            json!({"key":format!("{year:04}-{month:02}"),"items":visible,"limited":items.next().is_some(),"outside":hi<self.from||lo>self.to}),
        )
    }
}
#[derive(Debug, Clone, Copy)]
struct Stamp {
    at: DateTime<Tz>,
    all_day: bool,
}

#[derive(Default)]
struct Entry {
    uid: String,
    title: String,
    location: String,
    start: Option<Stamp>,
    end: Option<Stamp>,
    duration: Option<Duration>,
    rules: Vec<String>,
    extra: Vec<Stamp>,
    excluded: Vec<Stamp>,
    replaces: Option<Stamp>,
    cancelled: bool,
    invalid: bool,
}
fn zone(name: &str) -> Option<Tz> {
    let name = name.trim_matches('"').trim_start_matches('/');
    let name = match name {
        "Pacific Standard Time" => "America/Los_Angeles",
        "Mountain Standard Time" => "America/Denver",
        "Central Standard Time" => "America/Chicago",
        "Eastern Standard Time" => "America/New_York",
        "GMT Standard Time" => "Europe/London",
        "W. Europe Standard Time" => "Europe/Berlin",
        "India Standard Time" => "Asia/Kolkata",
        "Tokyo Standard Time" => "Asia/Tokyo",
        "China Standard Time" => "Asia/Shanghai",
        "AUS Eastern Standard Time" => "Australia/Sydney",
        _ => name,
    };
    if let Ok(tz) = name.parse::<chrono_tz::Tz>() {
        return Some(tz.into());
    }
    // Older Apple exports occasionally prefix an IANA name with a registry path.
    if name.starts_with("mozilla.org/") || name.starts_with("freeassociation.sourceforge.net/") {
        return name
            .splitn(3, '/')
            .nth(2)?
            .parse::<chrono_tz::Tz>()
            .ok()
            .map(Into::into);
    }
    None
}
fn stamp(value: &str, tz: Option<Tz>) -> Option<Stamp> {
    let value = value.trim();
    let utc = value.ends_with('Z');
    let field = value.trim_end_matches('Z');
    let all_day = field.len() == 8;
    let time = if all_day {
        NaiveDate::parse_from_str(field, "%Y%m%d")
            .ok()?
            .and_hms_opt(0, 0, 0)?
    } else {
        NaiveDateTime::parse_from_str(
            field,
            if field.len() == 13 {
                "%Y%m%dT%H%M"
            } else {
                "%Y%m%dT%H%M%S"
            },
        )
        .ok()?
    };
    if !(1800..=2300).contains(&time.year()) {
        return None;
    }
    // All-day dates are calendar labels. They do not move across time zones.
    let area = if utc || all_day { Tz::UTC } else { tz? };
    let at = area.from_local_datetime(&time).earliest()?;
    Some(Stamp { at, all_day })
}
fn duration(s: &str) -> Option<Duration> {
    let mut num = String::new();
    let mut secs = 0i64;
    let mut parsed = false;
    for ch in s.strip_prefix('P')?.chars() {
        if ch == 'T' && num.is_empty() {
            continue;
        }
        if ch.is_ascii_digit() {
            num.push(ch);
            continue;
        }
        let factor = match ch {
            'W' => 604800,
            'D' => 86400,
            'H' => 3600,
            'M' => 60,
            'S' => 1,
            _ => return None,
        };
        let add = num.parse::<i64>().ok()?.checked_mul(factor)?;
        secs = secs.checked_add(add)?;
        num.clear();
        parsed = true;
    }
    (parsed && num.is_empty() && secs <= 366 * 86400).then(|| Duration::seconds(secs))
}
fn text_value(value: &str) -> String {
    let mut escaped = false;
    let mut out = String::new();
    for ch in value.chars().take(400) {
        if escaped {
            out.push(if matches!(ch, 'n' | 'N') { ' ' } else { ch });
            escaped = false;
        } else if ch == '\\' {
            escaped = true
        } else if !ch.is_control() {
            out.push(ch)
        }
    }
    out.trim().chars().take(200).collect()
}

impl Entry {
    fn field(&mut self, name: &str, params: &str, value: &str, default_zone: Tz) {
        let tz = params
            .split(';')
            .filter_map(|s| s.split_once('='))
            .find(|(k, _)| k.eq_ignore_ascii_case("TZID"))
            .map_or(Some(default_zone), |(_, name)| zone(name));
        match name {
            "UID" => self.uid = value.chars().take(512).collect(),
            "SUMMARY" => self.title = text_value(value),
            "LOCATION" => self.location = text_value(value),
            "STATUS" => self.cancelled = value.eq_ignore_ascii_case("CANCELLED"),
            "DTSTART" => self.start = stamp(value, tz),
            "DTEND" => self.end = stamp(value, tz),
            "DURATION" => self.duration = duration(value),
            "RRULE" if self.rules.len() < 2 => self.rules.push(value.to_ascii_uppercase()),
            "RECURRENCE-ID" => {
                self.replaces = stamp(value, tz);
                self.invalid |= self.replaces.is_none();
            }
            "EXDATE" | "RDATE" => {
                let list = if name == "EXDATE" {
                    &mut self.excluded
                } else {
                    &mut self.extra
                };
                for v in value.split(',') {
                    if list.len() >= 4096 {
                        self.invalid = true;
                        break;
                    }
                    if let Some(date) = stamp(v, tz) {
                        list.push(date)
                    } else {
                        self.invalid = true;
                    }
                }
            }
            _ => (),
        }
    }
    fn span(&self, start: Stamp) -> Duration {
        self.end
            .map(|end| {
                if start.all_day {
                    end.at.date_naive() - start.at.date_naive()
                } else {
                    end.at - start.at
                }
            })
            .or(self.duration)
            .unwrap_or_else(|| {
                if start.all_day {
                    Duration::days(1)
                } else {
                    Duration::zero()
                }
            })
            .clamp(Duration::zero(), Duration::days(366))
    }
}

// Only day-or-slower recurrences are expanded. Bound combinatorial fan-out
// before passing a rule to the recurrence library.
fn recurrence(raw: &str, start: Stamp) -> Option<RRule> {
    if raw.len() > 650 || !raw.is_ascii() {
        return None;
    }
    let mut parts = Vec::new();
    let mut seen = HashSet::new();
    let mut until = None;
    for pair in raw.split(';') {
        let (key, value) = pair.split_once('=')?;
        if !seen.insert(key) || value.is_empty() || value.split(',').count() > 48 {
            return None;
        }
        match key {
            "FREQ" if matches!(value, "DAILY" | "WEEKLY" | "MONTHLY" | "YEARLY") => (),
            "INTERVAL" if (1..=500).contains(&value.parse::<u16>().ok()?) => (),
            "COUNT" if (1..=1_000_000).contains(&value.parse::<u32>().ok()?) => (),
            "BYDAY" | "BYMONTH" | "BYMONTHDAY" | "BYSETPOS" | "WKST" | "BYYEARDAY" | "BYWEEKNO" => {
            }
            "UNTIL" => {
                let dt = stamp(value, Some(start.at.timezone()))?;
                until = Some(if dt.all_day {
                    dt.at + Duration::days(1) - Duration::seconds(1)
                } else {
                    dt.at
                });
                continue;
            }
            _ => return None,
        }
        parts.push(pair);
    }
    if !seen.contains("FREQ") {
        return None;
    }
    let mut rule = parts.join(";").parse::<RRule<Unvalidated>>().ok()?;
    if let Some(end) = until {
        rule = rule.until(end)
    }
    rule.validate(start.at).ok()
}

fn read_entries(doc: &str) -> Result<Vec<Entry>> {
    let mut events = Vec::new();
    let mut entry: Option<Entry> = None;
    let (mut begin, mut end, mut nested) = (false, false, 0u32);
    let mut timezone = Tz::LOCAL;
    let mut process = |line: &str| -> Result<()> {
        let Some((header, value)) = line.split_once(':') else {
            return Ok(());
        };
        let (name, params) = header.split_once(';').unwrap_or((header, ""));
        let name = name.to_ascii_uppercase();
        if let Some(event) = entry.as_mut() {
            if name == "BEGIN" {
                nested = nested.saturating_add(1);
            } else if name == "END" {
                if nested > 0 {
                    nested -= 1;
                } else if value.eq_ignore_ascii_case("VEVENT") {
                    ensure!(
                        events.len() < MAX_EVENTS,
                        "This calendar contains too many events."
                    );
                    events.push(entry.take().unwrap());
                }
            } else if nested == 0 {
                event.field(&name, params, value, timezone)
            }
        } else if name == "BEGIN" && value.eq_ignore_ascii_case("VCALENDAR") {
            begin = true
        } else if name == "END" && value.eq_ignore_ascii_case("VCALENDAR") {
            end = true
        } else if name == "BEGIN" && value.eq_ignore_ascii_case("VEVENT") && begin {
            entry = Some(Entry::default());
        } else if name == "X-WR-TIMEZONE" {
            timezone = zone(value).unwrap_or(Tz::LOCAL);
        }
        Ok(())
    };
    let mut buf = String::new();
    for line in doc.trim_start_matches('\u{feff}').lines() {
        if let Some(tail) = line.strip_prefix([' ', '\t']) {
            if buf.len() < 16 * 1024 {
                buf.push_str(tail)
            }
        } else {
            process(&buf)?;
            buf.clear();
            buf.push_str(line);
        }
    }
    process(&buf)?;
    ensure!(
        begin && end && entry.is_none(),
        "Choose a complete iCalendar (.ics) feed or file."
    );
    Ok(events)
}
fn local_time(at: DateTime<Tz>, day: bool) -> NaiveDateTime {
    if day {
        at.naive_local()
    } else {
        at.with_timezone(&Local).naive_local()
    }
}
pub fn parse(bytes: &[u8], now: DateTime<Utc>) -> Result<Agenda> {
    ensure!(
        bytes.len() <= MAX_BYTES,
        "The calendar is larger than 8 MB."
    );
    let events = read_entries(
        std::str::from_utf8(bytes).context("Choose an iCalendar file encoded as UTF-8.")?,
    )?;
    let local = now.with_timezone(&Local).date_naive().with_day(1).unwrap();
    let from = (local - chrono::Months::new(12))
        .and_hms_opt(0, 0, 0)
        .unwrap();
    let to = (local + chrono::Months::new(19))
        .and_hms_opt(0, 0, 0)
        .unwrap();
    let first = now.with_timezone(&Tz::UTC) - Duration::days(405);
    let last = now.with_timezone(&Tz::UTC) + Duration::days(590);
    let mut result = Agenda {
        from: from.date().to_string(),
        to: (to.date() - Duration::days(1)).to_string(),
        ..Default::default()
    };
    let mut overridden: HashMap<&str, HashSet<i64>> = HashMap::new();
    for entry in &events {
        if !entry.uid.is_empty() {
            if let Some(replaced) = entry.replaces {
                overridden
                    .entry(&entry.uid)
                    .or_default()
                    .insert(replaced.at.timestamp());
            }
        }
    }
    let began = Instant::now();
    for event in &events {
        ensure!(
            began.elapsed() < Timeout::from_secs(10),
            "This calendar took too long to expand."
        );
        if event.cancelled {
            continue;
        }
        let Some(start) = event.start.filter(|_| !event.invalid) else {
            result.skipped += 1;
            continue;
        };
        let span = event.span(start);
        let mut dates = vec![start.at];
        dates.extend(event.extra.iter().map(|v| v.at));
        for raw in &event.rules {
            if let Some(rule) = recurrence(raw, start) {
                let occurrences = RRuleSet::new(start.at)
                    .rrule(rule)
                    .after(first - span)
                    .before(last)
                    .all(1500);
                if occurrences.limited {
                    result.skipped += 1;
                }
                dates.extend(occurrences.dates);
            } else {
                result.skipped += 1;
            }
        }
        let excluded = event
            .excluded
            .iter()
            .map(|d| d.at.timestamp())
            .collect::<HashSet<_>>();
        let replaced = overridden.get(event.uid.as_str());
        dates.sort_unstable();
        dates.dedup();
        for date in dates {
            if excluded.contains(&date.timestamp())
                || event.replaces.is_none()
                    && replaced.is_some_and(|s| s.contains(&date.timestamp()))
            {
                continue;
            }
            let start_time = local_time(date, start.all_day);
            let end_time = local_time(date + span, start.all_day);
            if end_time < from || start_time >= to {
                continue;
            }
            ensure!(
                result.items.len() < MAX_ITEMS,
                "This calendar has too many occurrences to display."
            );
            // DTEND is exclusive. A meeting ending at midnight belongs to
            // the preceding date only.
            let last_day =
                if end_time > start_time && end_time.time().num_seconds_from_midnight() == 0 {
                    end_time.date() - Duration::days(1)
                } else {
                    end_time.date()
                };
            result.items.push(Occurrence {
                start: start_time.date().to_string(),
                end: last_day.max(start_time.date()).to_string(),
                time: if start.all_day {
                    String::new()
                } else {
                    start_time.format("%H:%M").to_string()
                },
                until: if start.all_day || span.is_zero() {
                    String::new()
                } else {
                    end_time.format("%H:%M").to_string()
                },
                title: if event.title.is_empty() {
                    "Busy".into()
                } else {
                    event.title.clone()
                },
                location: event.location.clone(),
            });
        }
    }
    result
        .items
        .sort_by(|a, b| (&a.start, &a.time, &a.title).cmp(&(&b.start, &b.time, &b.title)));
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(input: &str) -> Agenda {
        parse(
            format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{input}\r\nEND:VCALENDAR\r\n").as_bytes(),
            Utc.with_ymd_and_hms(2026, 12, 15, 12, 0, 0).unwrap(),
        )
        .unwrap()
    }
    #[test]
    fn all_day_folding_escapes_and_alarm_isolation() {
        let events=fixture("BEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20261223\r\nDTEND;VALUE=DATE:20261226\r\nSUMMARY:Family\\, friends\r\n  and dinner\r\nLOCATION:Room\\; 2\\nWest\r\nBEGIN:VALARM\r\nSUMMARY:Ignore me\r\nEND:VALARM\r\nEND:VEVENT");
        let item = &events.items[0];
        assert_eq!(item.title, "Family, friends and dinner");
        assert_eq!(item.location, "Room; 2 West");
        assert_eq!(item.time, "");
        assert_eq!(item.end, "2026-12-25");
        assert_eq!(
            events.month(2026, 12).unwrap()["items"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert!(events.month(2026, 13).is_err());
    }
    #[test]
    fn recurring_with_exceptions_moves_and_cancellations() {
        let events=fixture("BEGIN:VEVENT\nUID:example\nDTSTART;VALUE=DATE:20261201\nRRULE:FREQ=WEEKLY;COUNT=5;BYDAY=TU\nEXDATE;VALUE=DATE:20261208\nSUMMARY:Meet\nEND:VEVENT\nBEGIN:VEVENT\nUID:example\nRECURRENCE-ID;VALUE=DATE:20261215\nDTSTART;VALUE=DATE:20261216\nSUMMARY:Moved\nEND:VEVENT\nBEGIN:VEVENT\nUID:example\nRECURRENCE-ID;VALUE=DATE:20261222\nSTATUS:CANCELLED\nEND:VEVENT");
        assert_eq!(events.skipped, 0);
        assert_eq!(
            events
                .items
                .iter()
                .map(|d| d.start.as_str())
                .collect::<Vec<_>>(),
            ["2026-12-01", "2026-12-16", "2026-12-29"]
        );
        assert_eq!(events.items[1].title, "Moved");
    }
    #[test]
    fn utc_local_and_dst() {
        let stamp1 = stamp("20261212T090000", zone("America/New_York")).unwrap();
        let utc = stamp("20261212T140000Z", None).unwrap();
        assert_eq!(stamp1.at, utc.at);
        let dst = stamp("20260701T090000", zone("America/New_York")).unwrap();
        assert_eq!(dst.at, stamp("20260701T130000Z", None).unwrap().at);
        let rows = fixture(
            "BEGIN:VEVENT\nDTSTART:20261212T090000\nDURATION:PT1H15M\nSUMMARY:Review\nEND:VEVENT",
        );
        assert_eq!(rows.items[0].time, "09:00");
        assert_eq!(rows.items[0].until, "10:15");
    }
    #[test]
    fn bounded_recurrences_dates_and_malformed_files() {
        let rows=fixture("BEGIN:VEVENT\nDTSTART;VALUE=DATE:20261230\nRRULE:FREQ=DAILY;UNTIL=20270102\nEND:VEVENT");
        assert_eq!(rows.items.len(), 4);
        assert_eq!(
            rows.month(2027, 1).unwrap()["items"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        let invalid=fixture("BEGIN:VEVENT\nDTSTART:20261218T120000\nRRULE:FREQ=SECONDLY;COUNT=999999\nEND:VEVENT\nBEGIN:VEVENT\nDTSTART:20261299\nEND:VEVENT");
        assert_eq!(invalid.skipped, 2);
        assert_eq!(invalid.items.len(), 1);
        assert!(parse(b"<html>Sign in</html>", Utc::now()).is_err());
        assert!(parse(b"BEGIN:VCALENDAR\nBEGIN:VEVENT\nEND:VCALENDAR", Utc::now()).is_err());
    }
}
