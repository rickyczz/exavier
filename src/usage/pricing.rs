// SPDX-License-Identifier: GPL-3.0-or-later
//! Standard text API equivalents in USD per million tokens, checked 2026-12-26.
//! https://developers.openai.com/api/docs/pricing.md
//! https://developers.openai.com/api/docs/models/gpt-5.2-codex
//! https://developers.openai.com/api/docs/models/gpt-5.1-codex-max
//! https://developers.openai.com/api/docs/models/gpt-5.1-codex-mini
//! https://developers.openai.com/api/docs/models/gpt-5-codex
//! https://developers.openai.com/api/docs/models/gpt-5
//! https://developers.openai.com/api/docs/models/gpt-5-mini
//! https://developers.openai.com/api/docs/models/gpt-5-nano
//! https://developers.openai.com/api/docs/models/o3
//! https://developers.openai.com/api/docs/models/o4-mini
//! https://platform.claude.com/docs/en/about-claude/pricing.md
//! https://ai.google.dev/gemini-api/docs/pricing
//! These are reference prices, not plan deductions. Evaluate the context tier per
//! request before combining days, sessions, or providers. Never guess a model.
use super::Tokens;
use serde::Serialize;

#[derive(Default, Clone, Copy, Debug, Serialize)]
pub(super) struct Estimate {
    input: f64,
    read: f64,
    write: f64,
    output: f64,
}
impl Estimate {
    pub(super) fn add(&mut self, amount: Self) {
        self.input += amount.input;
        self.read += amount.read;
        self.write += amount.write;
        self.output += amount.output;
    }
}

struct Rate {
    input: f64,
    read: Option<f64>,
    output: f64,
    writes: Option<(f64, f64)>,
}
impl Rate {
    fn text(input: f64, read: f64, output: f64) -> Self {
        Self {
            input,
            read: Some(read),
            output,
            writes: None,
        }
    }
    fn writes(mut self, long_multiplier: f64) -> Self {
        self.writes = Some((self.input * 1.25, self.input * long_multiplier));
        self
    }
    fn pro(input: f64, output: f64) -> Self {
        Self {
            input,
            read: None,
            output,
            writes: None,
        }
    }
    fn context(mut self, long: bool) -> Self {
        if long {
            self.input *= 2.;
            self.output *= 1.5;
            self.read = self.read.map(|rate| rate * 2.);
            self.writes = self.writes.map(|(a, b)| (a * 2., b * 2.));
        }
        self
    }
}

fn model_id(model: &str) -> String {
    let model = model.trim().to_ascii_lowercase();
    let id = model.rsplit('/').next().unwrap_or_default();
    // Strip only dated model snapshots, keeping versions, sizes and product names.
    let id = [10, 8]
        .into_iter()
        .find_map(|len| {
            let (name, date) = id.split_at_checked(id.len().checked_sub(len)?)?;
            let name = name.strip_suffix('-')?;
            let valid = date.bytes().enumerate().all(|(i, b)| {
                if len == 10 && matches!(i, 4 | 7) {
                    b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            });
            valid.then_some(name)
        })
        .unwrap_or(id);
    if id.starts_with("claude-") {
        id.replace('.', "-")
    } else {
        id.to_owned()
    }
}

fn rate(model: &str, prompt: u64, at: i64) -> Option<Rate> {
    let long = prompt > 272_000;
    let openai = |input, read, output| Rate::text(input, read, output).writes(2.5).context(long);
    let claude = |input, read, output| Rate::text(input, read, output).writes(2.);
    let row = match model_id(model).as_str() {
        "gpt-6.3-astra" | "gpt-6.2-astra" => openai(8., 0.40, 40.),
        "gpt-6.2-sol" | "gpt-6.1-sol" => openai(2., 0.10, 10.),
        "gpt-6.1-terra" => openai(1., 0.05, 5.),
        "gpt-6-astra" => openai(10., 1., 50.),
        "gpt-6-sol" => openai(2., 0.20, 10.),
        "gpt-6-luna" => openai(0.10, 0.01, 0.50),
        "gpt-5.6-sol" => openai(5., 0.50, 30.),
        "gpt-5.6-terra" => openai(2., 0.20, 12.),
        "gpt-5.6-luna" => openai(0.20, 0.02, 1.20),
        "gpt-5.5" => Rate::text(5., 0.50, 30.).context(long),
        "gpt-5.4" => Rate::text(2.50, 0.25, 15.).context(long),
        "gpt-5.5-pro" | "gpt-5.4-pro" => Rate::pro(30., 180.).context(long),
        "gpt-5.4-mini" => Rate::text(0.75, 0.075, 4.50),
        "gpt-5.4-nano" => Rate::text(0.20, 0.02, 1.25),
        "gpt-5.3-codex" | "gpt-5.2-codex" | "gpt-5.2" => Rate::text(1.75, 0.175, 14.),
        "gpt-5.2-pro" => Rate::pro(21., 168.),
        "gpt-5.1-codex" | "gpt-5.1-codex-max" | "gpt-5.1" | "gpt-5-codex" | "gpt-5" => {
            Rate::text(1.25, 0.125, 10.)
        }
        "gpt-5.1-codex-mini" | "gpt-5-mini" => Rate::text(0.25, 0.025, 2.),
        "gpt-5-nano" => Rate::text(0.05, 0.005, 0.40),
        "o4-mini" => Rate::text(1.10, 0.275, 4.40),
        "gpt-4.1" | "o3" => Rate::text(2., 0.50, 8.),
        "gpt-4.1-mini" => Rate::text(0.40, 0.10, 1.60),
        "gpt-4o" => Rate::text(2.50, 1.25, 10.),
        "gpt-4o-mini" => Rate::text(0.15, 0.075, 0.60),
        "claude-fable-5-2" | "claude-mythos-5-2" => claude(8., 0.20, 40.),
        "claude-fable-5-1" | "claude-mythos-5-1" => claude(10., 0.25, 50.),
        "claude-fable-5" | "claude-mythos-5" => claude(10., 1., 50.),
        "claude-opus-5-6" | "claude-opus-5-5" => claude(4., 0.20, 20.),
        "claude-opus-5" | "claude-opus-4-8" | "claude-opus-4-7" | "claude-opus-4-6"
        | "claude-opus-4-5" => claude(5., 0.50, 25.),
        "claude-opus-4-1" | "claude-opus-4" => claude(15., 1.50, 75.),
        "claude-sonnet-5-6" | "claude-sonnet-5-5" => claude(2., 0.10, 10.),
        "claude-sonnet-5" => claude(2., 0.20, 10.),
        "claude-sonnet-4-6" | "claude-sonnet-4-5" | "claude-sonnet-4" => claude(3., 0.30, 15.),
        "claude-haiku-5-5" if prompt > 100_000 => claude(0.50, 0.05, 2.50),
        "claude-haiku-5-5" => claude(0.10, 0.01, 0.50),
        "claude-haiku-4-5" => claude(1., 0.10, 5.),
        "gemini-4-carbon" => Rate::text(4., 0.20, 20.),
        // The introductory price ends at the start of 2027 (UTC).
        "gemini-3.6-flash" if at < 1_798_761_600 => Rate::text(0.75, 0.075, 3.75),
        "gemini-3.6-flash" => Rate::text(1.50, 0.15, 7.50),
        "gemini-3.5-flash-lite" => Rate::text(0.30, 0.03, 2.50),
        "gemini-3.1-pro-preview" => Rate::text(2., 0.20, 12.).context(prompt > 200_000),
        "gemini-3-flash-preview" => Rate::text(0.50, 0.05, 3.),
        _ => return None,
    };
    Some(row)
}

pub(super) fn estimate(model: &str, tokens: Tokens, at: i64) -> Option<Estimate> {
    if tokens.unsplit || tokens.total() == 0 {
        return None;
    }
    let prompt = tokens.input + tokens.cache;
    // A cumulative session delta need not be one long prompt. Apply standard
    // short-context rates unless this record represents an individual request.
    let prices = rate(model, if tokens.aggregate { 0 } else { prompt }, at)?;
    let hits = tokens.cache.checked_sub(tokens.writes)?;
    let short = tokens.writes.checked_sub(tokens.long_writes)?;
    let input = tokens.input as f64 * prices.input;
    let output = tokens.output as f64 * prices.output;
    let read = if hits == 0 {
        0.
    } else {
        hits as f64 * prices.read?
    };
    let write = if tokens.writes == 0 {
        0.
    } else {
        let (normal, long) = prices.writes?;
        short as f64 * normal + tokens.long_writes as f64 * long
    };
    Some(Estimate {
        input: input / 1e6,
        output: output / 1e6,
        read: read / 1e6,
        write: write / 1e6,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn quote(model: &str, prompt: u64) -> Estimate {
        estimate(
            model,
            Tokens {
                input: prompt,
                output: 1000,
                ..Default::default()
            },
            0,
        )
        .unwrap()
    }
    #[test]
    fn tiers_and_dates_are_matched_at_request_level() {
        assert_eq!(quote("openai/gpt-5.4-2026-03-05", 272_000).output, 0.015);
        assert_eq!(quote("GPT-5.4", 272_001).output, 0.0225);
        assert_eq!(quote("claude-haiku-5.5", 100_000).output, 0.0005);
        assert_eq!(quote("claude-haiku-5-5", 100_001).output, 0.0025);
        assert_eq!(quote("claude-sonnet-4-5-20250929", 1).output, 0.015);
        assert_eq!(quote("gemini-3.1-pro-preview", 200_001).output, 0.018);
        let cumulative = Tokens {
            input: 400_000,
            aggregate: true,
            ..Default::default()
        };
        assert_eq!(estimate("gpt-5.4", cumulative, 0).unwrap().input, 1.);
    }
    #[test]
    fn unknown_rates_and_missing_token_splits_are_unpriced() {
        let mut t = Tokens {
            cache: 10,
            ..Default::default()
        };
        for id in ["", "custom", "gpt-5.4-test", "gpt-5.4-pro", "unlisted-🪶"] {
            assert!(estimate(id, t, 0).is_none());
        }
        t.unsplit = true;
        assert!(estimate("gpt-5.4", t, 0).is_none());
    }
}
