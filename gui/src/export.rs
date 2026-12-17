use crate::{preferences::Format, session::Run};
use page_validation::JsonValidationReport;
use regex::Regex;
use std::{
    fmt::Write as _,
    io::{self, Write},
    path::Path,
    sync::LazyLock,
};
use tempfile::NamedTempFile;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

fn redact(text: &str, path: &Path) -> String {
    // Replace the exact input and directory first, including names with spaces.
    let mut clean = text.replace(path.to_string_lossy().as_ref(), "[path]");
    if let Some(parent) = path
        .parent()
        .filter(|p| p.parent().is_some() && !p.as_os_str().is_empty())
    {
        clean = clean.replace(parent.to_string_lossy().as_ref(), "[folder]");
    }
    static LOCAL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i)(?:file:/+|[a-z]:[\\/]|\\\\|~/|/(?:[^/\s"'<>]+/)+)[^\r\n"'<>]*"#)
            .expect("path pattern")
    });
    LOCAL.replace_all(&clean, "[path]").into_owned()
}

pub fn json(run: &Run, private: bool) -> JsonValidationReport {
    let mut json = run.json();
    if private {
        json.source = None;
        for failure in &mut json.failures {
            failure.message = redact(&failure.message, &run.path);
        }
        if let Some(error) = &mut json.error {
            error.message = redact(&error.message, &run.path);
        }
    }
    json
}

pub fn name(run: &Run, private: bool) -> String {
    if private {
        run.path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    } else {
        run.path.display().to_string()
    }
}

pub fn text(run: &Run, private: bool, finding: Option<&str>) -> String {
    let mut out = format!(
        "{} · {}\n{} · page {} · {}\n",
        name(run, private),
        run.status().label(),
        run.date.to_rfc3339(),
        VERSION,
        run.profile()
            .map_or_else(|| "Profile unavailable".into(), |p| p.to_string())
    );
    match &run.result {
        Ok(report) => {
            let counts = report.rules;
            writeln!(
                out,
                "{} failed · {} passed · {} total",
                counts.failed, counts.passed, counts.total
            )
            .unwrap();
            if report.is_compliant {
                out.push_str("All implemented checks passed.\n");
            }
            if report.profile == page_validation::ValidationProfile::PdfUa1 {
                out.push_str("Automated checks alone cannot establish full accessibility.\n");
            }
            for f in &report.failures {
                if finding.is_none_or(|id| id == f.rule_id) {
                    let message = if private {
                        redact(&f.message, &run.path)
                    } else {
                        f.message.clone()
                    };
                    writeln!(out, "\n{} · {}\n{}", f.rule_id, f.category, message).unwrap();
                    for loc in &f.locations {
                        writeln!(out, "  {loc}").unwrap();
                    }
                }
            }
        }
        Err((_, report)) => {
            if let Some(error) = &report.error {
                writeln!(
                    out,
                    "{} · {}",
                    error.rule_id,
                    if private {
                        redact(&error.message, &run.path)
                    } else {
                        error.message.clone()
                    }
                )
                .unwrap();
            }
        }
    }
    out
}

pub fn render(runs: &[&Run], format: Format, private: bool) -> io::Result<String> {
    Ok(match format {
        Format::Csv => csv(runs, private),
        Format::Html => html(runs, private),
        Format::Text => runs
            .iter()
            .map(|r| text(r, private, None))
            .collect::<Vec<_>>()
            .join("\n"),
        Format::Json => {
            let results = runs.iter().map(|r| json(r, private)).collect::<Vec<_>>();
            if let [one] = results.as_slice() {
                serde_json::to_string_pretty(one)?
            } else {
                serde_json::to_string_pretty(&results)?
            }
        }
    })
}

// A fresh destination also protects aliases, hard links and a replacement
// appearing between the native dialog and the write.
pub fn save(path: &Path, contents: &str) -> io::Result<()> {
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
    {
        return Err(io::Error::other(
            "Choose a report filename without a PDF extension.",
        ));
    }
    let mut file = NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    file.write_all(contents.as_bytes())?;
    file.persist_noclobber(path).map_err(|e| e.error)?;
    Ok(())
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn html(runs: &[&Run], private: bool) -> String {
    use crate::explanations::explanation;
    let mut out = String::from(
        r#"<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>page validation report</title>
<style>body{font:1rem/1.6 Inter,sans-serif;max-width:65rem;margin:auto;padding:2rem;color:#071a38;background:#f1f5f9;overflow-wrap:anywhere}section{padding:1rem;background:white;border:1px solid #cbd5e1;border-radius:12px;margin:1rem 0}article{border-top:1px solid #cbd5e1}a{color:#006345}summary{cursor:pointer}h1,h2,h3{line-height:1.2}</style>
<main><h1 id="top">PDF validation report</h1><nav aria-label="Documents"><ol>"#,
    );
    for (i, run) in runs.iter().enumerate() {
        write!(
            out,
            "<li><a href=\"#run-{i}\">{}</a> · {}</li>",
            escape(&name(run, private)),
            run.status().label()
        )
        .unwrap();
    }
    out.push_str("</ol></nav>");
    for (i, run) in runs.iter().enumerate() {
        let result = json(run, private);
        let profile = run
            .profile()
            .map_or_else(|| "Profile unavailable".into(), |p| p.to_string());
        write!(
            out,
            "<section><h2 id=\"run-{i}\">{}</h2><p>{} · {profile} · {} · page {VERSION}</p>",
            escape(&name(run, private)),
            run.status().label(),
            run.date.to_rfc3339()
        )
        .unwrap();
        if let Some(error) = result.error {
            write!(
                out,
                "<p>{} · {}</p>",
                escape(&error.rule_id),
                escape(&error.message)
            )
            .unwrap();
        }
        if let Some(r) = result.rules {
            write!(
                out,
                "<p>{} failed · {} passed · {} total rules</p>",
                r.failed, r.passed, r.total
            )
            .unwrap();
            if result.is_compliant {
                out.push_str("<p>All implemented checks passed.</p>");
            }
            if result.profile == Some(page_validation::ValidationProfile::PdfUa1) {
                out.push_str("<p>Automated checks alone cannot establish full accessibility.</p>");
            }
        }
        if !result.failures.is_empty() {
            out.push_str("<nav aria-label=\"Findings\"><ol>");
            for (j, f) in result.failures.iter().enumerate() {
                write!(
                    out,
                    "<li><a href=\"#finding-{i}-{j}\">{}</a></li>",
                    escape(&f.rule_id)
                )
                .unwrap();
            }
            out.push_str("</ol></nav>");
        }
        for (j, f) in result.failures.iter().enumerate() {
            let (title, why) = explanation(&f.rule_id).unwrap_or((&f.message, ""));
            write!(
                out,
                "<article><h3 id=\"finding-{i}-{j}\">{}</h3>",
                escape(title)
            )
            .unwrap();
            if !why.is_empty() {
                write!(out, "<p>{}</p>", escape(why)).unwrap();
            }
            write!(
                out,
                "<details><summary>Technical details</summary><p>{} · {}</p><p>{}</p></details>",
                escape(&f.rule_id),
                f.category,
                escape(&f.message)
            )
            .unwrap();
            if f.locations.is_empty() {
                out.push_str("<p>No object location available.</p>");
            } else {
                out.push_str("<ul>");
                for location in &f.locations {
                    write!(out, "<li>{location}</li>").unwrap();
                }
                out.push_str("</ul>");
            }
            out.push_str("</article>");
        }
        out.push_str("<a href=\"#top\">Back to summary</a></section>");
    }
    out.push_str("</main></html>");
    out
}

fn csv_cell(value: &str) -> String {
    let unsafe_start = value
        .trim_start_matches(|c: char| c.is_whitespace() || c.is_control() || c == '\u{feff}')
        .starts_with(['=', '+', '-', '@', '＝', '＋', '－', '＠'])
        || value.starts_with(['\t', '\n', '\r']);
    let prefix = if unsafe_start { "'" } else { "" };
    format!("\"{prefix}{}\"", value.replace('"', "\"\""))
}

fn csv(runs: &[&Run], private: bool) -> String {
    let mut out = String::from(
        "File,Requested profile,Effective profile,Status,Failed rules,Passed rules,Total rules,Duration (ms),Checked (UTC),Engine,Error\r\n",
    );
    for run in runs {
        let r = run.result.as_ref().ok();
        let error = run
            .result
            .as_ref()
            .err()
            .and_then(|(_, json)| json.error.as_ref())
            .map(|e| {
                if private {
                    redact(&e.message, &run.path)
                } else {
                    e.message.clone()
                }
            })
            .unwrap_or_default();
        let fields = [
            name(run, private),
            run.requested
                .map_or_else(|| "Auto-detect".into(), |p| p.to_string()),
            r.map(|r| r.profile.to_string()).unwrap_or_default(),
            run.status().label().into(),
            r.map(|r| r.rules.failed.to_string()).unwrap_or_default(),
            r.map(|r| r.rules.passed.to_string()).unwrap_or_default(),
            r.map(|r| r.rules.total.to_string()).unwrap_or_default(),
            format!("{:.3}", run.elapsed.as_secs_f64() * 1000.),
            run.date.to_rfc3339(),
            run.engine.into(),
            error,
        ];
        out.push_str(
            &fields
                .iter()
                .map(|v| csv_cell(v))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push_str("\r\n");
    }
    out
}
