// SPDX-License-Identifier: GPL-3.0-or-later
//! Local read-only cost summary, using the same consent gates as the UI.
//! No transcript text, file names, session identifiers or project labels are printed.
use anyhow::{ensure, Context, Result};
use chrono::{DateTime, Local};
use exavier::{
    prefs::{self, Preferences},
    usage::Reader,
};
use serde_json::{json, Value};
use std::path::PathBuf;

fn amounts(row: &Value, tokens: &Value) -> Value {
    let estimate: f64 = ["input", "read", "write", "output"]
        .into_iter()
        .filter_map(|k| row["estimate"][k].as_f64())
        .sum();
    let total: u64 = ["input", "cache", "output"]
        .into_iter()
        .filter_map(|k| tokens[k].as_u64())
        .sum();
    let priced = row["reportedRecords"].as_u64().unwrap_or_default()
        + row["estimatedRecords"].as_u64().unwrap_or_default();
    json!({
        "tokens": total, "types":tokens, "records": row["records"], "priced": priced,
        "reported":row["cost"], "apiEstimate": (row["estimatedRecords"].as_u64().unwrap_or_default()>0).then_some(estimate),
        "usd": (priced>0).then_some(estimate + row["cost"].as_f64().unwrap_or_default())
    })
}
fn time(v: &Value) -> Option<String> {
    let dt = DateTime::from_timestamp(v.as_i64()?, 0)?;
    Some(dt.with_timezone(&Local).format("%H:%M").to_string())
}
fn main() -> Result<()> {
    let config = PathBuf::from(std::env::var_os("LOCALAPPDATA").context("Missing Local AppData")?)
        .join("Exavier/Compact/settings.json");
    let mut p: Preferences = prefs::load(&config)?;
    p.normalize();
    ensure!(
        p.active("notchAgents") && !p.providers.is_empty(),
        "Enable AI usage and choose a source in Settings first."
    );
    let rows = Reader::default().scan(&p.providers, &p.provider_files, false);
    println!(
        "Local snapshot {}",
        Local::now().format("%Y-%m-%d %H:%M %:z")
    );
    for row in rows.as_array().context("Missing usage summary")? {
        if row["monthly"]["records"] == 0 && row["issue"] != true {
            continue;
        }
        let day = &row["daily"];
        let month = &row["monthly"];
        let sessions = day["sessions"]
            .as_array()
            .context("Missing session data")?
            .iter()
            .map(|s| {
                let mut values = amounts(s, &s["totals"]);
                values["first"] = json!(time(&s["first"]));
                values["last"] = json!(time(&s["last"]));
                if s["ungrouped"] == true {
                    values["ungrouped"] = json!(true);
                }
                values
            })
            .collect::<Vec<_>>();
        println!(
            "{}",
            json!({"source":row["provider"],"incomplete":row["issue"],
            "today":amounts(day,&day["totals"]), "7d":amounts(row,&row["week"]),
            "30d":amounts(month,&month["totals"]),
            "sessionCount": day["sessionCount"], "sessions":sessions})
        );
    }
    Ok(())
}
