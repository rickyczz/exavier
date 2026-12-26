// SPDX-License-Identifier: GPL-3.0-or-later
//! Local, text-based file conversion. The host selects both paths with native
//! file dialogs. A WebView message can only identify a supported format pair.
use crate::{
    platform, prefs,
    shell::{self, Event},
};
use anyhow::{bail, ensure, Context, Result};
use pulldown_cmark::{Event as Mark, Parser, Tag, TagEnd};
use serde_json::{json, Map, Value};
use std::{
    collections::HashSet,
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
use windows::Win32::Foundation::HWND;

const INPUT: u64 = 4 * 1024 * 1024;
const OUTPUT: usize = 24 * 1024 * 1024;
const MAX_ROWS: usize = 100_000;

#[derive(Default)]
struct Sink(Vec<u8>);
impl Write for Sink {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.0.len().saturating_add(buf.len()) > OUTPUT {
            return Err(io::Error::other("The converted file exceeds 24 MB."));
        }
        self.0.extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn pair(src: &str, dst: &str) -> bool {
    src != dst
        && matches!(
            (src, dst),
            ("csv" | "tsv" | "json", "csv" | "tsv" | "json")
                | ("md", "html" | "txt")
                | ("txt", "html" | "rtf")
        )
}
fn table_output(dst: &str) -> csv::Writer<Sink> {
    csv::WriterBuilder::new()
        .delimiter(if dst == "tsv" { b'\t' } else { b',' })
        .terminator(csv::Terminator::CRLF)
        .from_writer(Sink::default())
}
fn columns<'a>(fields: impl Iterator<Item = &'a str>) -> Result<()> {
    let mut seen = HashSet::new();
    for field in fields {
        ensure!(
            !field.trim().is_empty() && field.len() <= 1024 && seen.insert(field),
            "Column names must be unique and non-empty."
        );
        ensure!(
            seen.len() <= 512,
            "Choose a table with at most 512 columns."
        );
    }
    ensure!(!seen.is_empty(), "The table has no columns.");
    Ok(())
}
fn safe_cells<'a>(fields: impl Iterator<Item = &'a str>) -> Result<()> {
    for field in fields {
        let plain = field
            .trim_start_matches(|c: char| c.is_whitespace() || c.is_control() || c == '\u{feff}');
        if plain.starts_with(['=', '+', '-', '@', '＝', '＋', '－', '＠'])
            && !plain.parse::<f64>().is_ok_and(f64::is_finite)
        {
            bail!("This table contains a possible spreadsheet formula. Save those cells as explicit text first.");
        }
    }
    Ok(())
}
fn from_delimited(text: &str, src: &str, dst: &str) -> Result<Sink> {
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(if src == "tsv" { b'\t' } else { b',' })
        .from_reader(text.as_bytes());
    let names = reader.headers()?.clone();
    columns(names.iter())?;
    let mut writer = table_output(dst);
    let mut output = Sink::default();
    if dst == "json" {
        output.write_all(b"[\n")?;
    } else {
        safe_cells(names.iter())?;
        writer.write_record(&names)?;
    }
    for (index, record) in reader.records().enumerate() {
        ensure!(
            index < MAX_ROWS,
            "Choose a table with at most 100,000 records."
        );
        let record = record.context("The table has mismatched column counts or invalid text.")?;
        if dst == "json" {
            if index > 0 {
                output.write_all(b",\n")?
            }
            let row: Map<String, Value> = names
                .iter()
                .zip(record.iter())
                .map(|(key, v)| (key.to_owned(), json!(v)))
                .collect();
            serde_json::to_writer(&mut output, &row)?;
        } else {
            safe_cells(record.iter())?;
            writer.write_record(&record)?;
        }
    }
    if dst == "json" {
        output.write_all(b"\n]\n")?;
        Ok(output)
    } else {
        writer.into_inner().map_err(|e| e.into_error().into())
    }
}

fn from_json(text: &str, dst: &str) -> Result<Sink> {
    let rows: Vec<Map<String, Value>> = serde_json::from_str(text)
        .context("Choose a JSON array of flat objects with matching keys.")?;
    ensure!(
        rows.len() <= MAX_ROWS,
        "Choose a table with at most 100,000 records."
    );
    let first = rows.first().context("The JSON array has no rows.")?;
    columns(first.keys().map(String::as_str))?;
    safe_cells(first.keys().map(String::as_str))?;
    let keys: Vec<_> = first.keys().collect();
    let mut writer = table_output(dst);
    writer.write_record(&keys)?;
    for row in &rows {
        ensure!(row.len() == keys.len(), "All rows must have matching keys.");
        let mut fields = Vec::with_capacity(keys.len());
        for key in &keys {
            fields.push(
                match row.get(*key).context("All rows must have matching keys.")? {
                    Value::String(s) => s.clone(),
                    Value::Null => String::new(),
                    Value::Number(n) => n.to_string(),
                    Value::Bool(b) => b.to_string(),
                    _ => bail!("Nested JSON values cannot be saved as spreadsheet cells."),
                },
            );
        }
        safe_cells(fields.iter().map(String::as_str))?;
        writer.write_record(fields)?;
    }
    writer.into_inner().map_err(|e| e.into_error().into())
}

fn document(text: &str, src: &str, dst: &str) -> Result<Sink> {
    let mut out = Sink::default();
    if dst == "rtf" {
        out.write_all(br"{\rtf1\ansi\deff0{\fonttbl{\f0 Segoe UI;}}\f0\fs22\uc1 ")?;
        for c in text
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .encode_utf16()
        {
            match c {
                10 => out.write_all(br"\par ")?,
                9 => out.write_all(br"\tab ")?,
                92 | 123 | 125 => out.write_all(&[b'\\', c as u8])?,
                32..=126 => out.write_all(&[c as u8])?,
                _ => write!(&mut out, "\\u{}?", c as i16)?,
            }
        }
        out.write_all(b"}")?;
        return Ok(out);
    }
    // Preserve link and image labels without making an exported page depend on
    // network resources. Render any raw HTML as text.
    let parsed = Parser::new(text).filter_map(|e| match e {
        Mark::Html(t) | Mark::InlineHtml(t) => Some(Mark::Text(t)),
        Mark::Start(Tag::Image { .. } | Tag::Link { .. })
        | Mark::End(TagEnd::Image | TagEnd::Link) => None,
        other => Some(other),
    });
    if dst == "txt" {
        for item in parsed {
            match item {
                Mark::Text(v) | Mark::Code(v) => out.write_all(v.as_bytes())?,
                Mark::Start(Tag::Item) => out.write_all(b"- ")?,
                Mark::End(
                    TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::Item | TagEnd::CodeBlock,
                )
                | Mark::HardBreak
                | Mark::SoftBreak
                | Mark::Rule => out.write_all(b"\r\n")?,
                _ => (),
            }
        }
    } else {
        out.write_all(br#"<!doctype html><html><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Document</title><style>body{font:17px/1.6 system-ui,sans-serif;margin:3rem auto;padding:0 1.2rem;max-width:44rem;overflow-wrap:anywhere;color:#1f2329}pre{white-space:pre-wrap;font:inherit}code{font-size:.9em}</style></head><body>"#)?;
        if src == "md" {
            pulldown_cmark::html::write_html_io(&mut out, parsed)?;
        } else {
            out.write_all(b"<pre>")?;
            pulldown_cmark::html::write_html_io(
                &mut out,
                std::iter::once(Mark::Text(text.into())),
            )?;
            out.write_all(b"</pre>")?;
        }
        out.write_all(b"</body></html>")?;
    }
    Ok(out)
}
fn convert(input: &[u8], src: &str, dst: &str) -> Result<Vec<u8>> {
    ensure!(pair(src, dst), "Choose two supported file types.");
    ensure!(input.len() as u64 <= INPUT, "Choose a file up to 4 MB.");
    let text = std::str::from_utf8(input)
        .context("Choose a UTF-8 file.")?
        .trim_start_matches('\u{feff}');
    ensure!(
        !text.contains('\0'),
        "Choose UTF-8 text, not a binary file."
    );
    let result = match src {
        "csv" | "tsv" => from_delimited(text, src, dst)?,
        "json" => from_json(text, dst)?,
        "md" | "txt" => document(text, src, dst)?,
        _ => bail!("Unsupported format."),
    };
    Ok(result.0)
}

fn extension(path: &Path, format: &str) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(format))
}
fn run(input: PathBuf, output: PathBuf, src: &str, dst: &str) -> Result<usize> {
    ensure!(
        pair(src, dst) && extension(&input, src) && extension(&output, dst),
        "Choose the selected file types."
    );
    let mut bytes = Vec::new();
    let source = fs::File::open(&input).context("Cannot open the source file.")?;
    ensure!(source.metadata()?.is_file(), "Choose a regular file.");
    source.take(INPUT + 1).read_to_end(&mut bytes)?;
    let result = convert(&bytes, src, dst)?;
    if output.exists() {
        ensure!(
            fs::canonicalize(&input)? != fs::canonicalize(&output)?,
            "Save the output under a different name."
        );
    }
    prefs::write_atomic(&output, &result).context("Windows could not save the converted file.")?;
    Ok(result.len())
}
pub fn choose(hwnd: HWND, src: &str, dst: &str) -> Result<bool> {
    ensure!(pair(src, dst), "Unsupported conversion.");
    let dialog_kind = |format: &str| format!("convert-{format}");
    let Some(input) = platform::choose(hwnd, None, &dialog_kind(src)) else {
        return Ok(false);
    };
    ensure!(extension(&input, src), "Choose a .{src} file.");
    let base = input
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .chars()
        .take(74)
        .collect::<String>();
    let output_name = format!("{base}-converted.{dst}");
    let Some(output) = platform::choose(hwnd, Some(&output_name), &dialog_kind(dst)) else {
        return Ok(false);
    };
    ensure!(extension(&output, dst), "Use the .{dst} extension.");
    let (from, to) = (src.to_owned(), dst.to_owned());
    std::thread::Builder::new()
        .name("file-converter".into())
        .spawn(move || {
            let data = match run(input, output, &from, &to) {
                Ok(size) => json!({"size":size,"format":to}),
                Err(err) => json!({"error":err.to_string()}),
            };
            shell::send(Event::Data("conversion", data));
        })?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn table_roundtrip_preserves_order_and_quoting() {
        let input = "\u{feff}Title,Address,Code\r\n\"Two, words\",\"A\nB\",0015\r\nCafé,,42\r\n";
        let json = convert(input.as_bytes(), "csv", "json").unwrap();
        let rows: Value = serde_json::from_slice(&json).unwrap();
        assert_eq!(rows[0]["Code"], "0015");
        assert_eq!(rows[0]["Address"], "A\nB");
        let tsv = convert(&json, "json", "tsv").unwrap();
        let csv = convert(&tsv, "tsv", "csv").unwrap();
        assert_eq!(
            String::from_utf8(csv).unwrap(),
            input.trim_start_matches('\u{feff}')
        );
    }
    #[test]
    fn rejects_unsafe_or_lossy_spreadsheet_rows() {
        for bad in [
            r#"[{"key":" =1+2"}]"#,
            r#"[{"key":"@bad"}]"#,
            r#"[{"name":1},{"id":2}]"#,
            r#"[{"data":{"nested":2}}]"#,
        ] {
            assert!(convert(bad.as_bytes(), "json", "csv").is_err());
        }
        assert!(convert(b"id,id\r\n1,2", "csv", "json").is_err());
        assert!(convert(b"first,last\none", "csv", "tsv").is_err());
        assert!(convert(b"cost\n-1.25\n", "csv", "tsv").is_ok());
        assert!(convert(b"", "md", "exe").is_err());
        assert!(convert(&[0xff, 0xfe], "txt", "html").is_err());
    }
    #[test]
    fn inert_markdown_and_plain_text() {
        let input=b"# Notes\n\n**Hello** [label](https://example.org)\n\n<img src='unsafe'>\n\n![alt](https://example.org/pic)";
        let html = String::from_utf8(convert(input, "md", "html").unwrap()).unwrap();
        assert!(html.contains("<h1>Notes</h1>") && html.contains("<strong>Hello</strong>"));
        assert!(!html.contains("example.org") && !html.contains("<img"));
        let txt = String::from_utf8(convert(input, "md", "txt").unwrap()).unwrap();
        assert!(txt.contains("Notes") && txt.contains("Hello label") && !txt.contains("**"));
        let rtf = String::from_utf8(convert("Café {line}\r\n".as_bytes(), "txt", "rtf").unwrap())
            .unwrap();
        assert!(rtf.contains(r"Caf\u233? \{line\}\par "));
        let html =
            String::from_utf8(convert(b"<script>1</script>", "txt", "html").unwrap()).unwrap();
        assert!(html.contains("&lt;script&gt;") && !html.contains("<script>"));
    }
    #[test]
    fn file_roundtrip_keeps_original() {
        let dir = std::env::temp_dir().join(format!(
            "Exavier-convert-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        ));
        fs::create_dir(&dir).unwrap();
        let input = dir.join("entries.csv");
        let output = dir.join("entries.json");
        fs::write(&input, b"Code\n002\n").unwrap();
        assert!(run(input.clone(), input.clone(), "csv", "json").is_err());
        assert!(run(input.clone(), output.clone(), "csv", "json").unwrap() > 0);
        assert_eq!(fs::read(&input).unwrap(), b"Code\n002\n");
        assert_eq!(
            serde_json::from_slice::<Value>(&fs::read(&output).unwrap()).unwrap()[0]["Code"],
            "002"
        );
        fs::remove_file(input).unwrap();
        fs::remove_file(output).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
