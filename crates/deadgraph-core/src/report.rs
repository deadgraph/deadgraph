//! Report renderers. Each returns a String. Nothing here prints or exits.

use std::collections::BTreeMap;

use crate::analyze::Analysis;
use crate::issue::{Code, Confidence, Issue, Severity};

/// Issues that pass the confidence filter, with the count of hidden low-confidence ones.
pub struct Visible<'a> {
    pub issues: Vec<&'a Issue>,
    pub hidden_low: usize,
}

pub fn visible(a: &Analysis) -> Visible<'_> {
    let mut hidden_low = 0;
    let mut issues = Vec::new();
    for i in &a.issues {
        if i.confidence < a.min_confidence {
            if i.confidence == Confidence::Low {
                hidden_low += 1;
            }
            continue;
        }
        issues.push(i);
    }
    Visible { issues, hidden_low }
}

impl Visible<'_> {
    /// Error-level issues that count toward the exit code.
    pub fn error_count(&self) -> usize {
        self.issues
            .iter()
            .filter(|i| i.severity == Severity::Error)
            .count()
    }
}

fn by_code<'a>(issues: &[&'a Issue]) -> BTreeMap<Code, Vec<&'a Issue>> {
    let mut m: BTreeMap<Code, Vec<&Issue>> = BTreeMap::new();
    for i in issues {
        m.entry(i.code).or_default().push(i);
    }
    m
}

/// Human-readable report, grouped by code (SPEC section 10, Text).
pub fn text(a: &Analysis, v: &Visible) -> String {
    let mut out = String::new();
    for (code, list) in by_code(&v.issues) {
        out.push_str(&format!("{} ({})\n", code.as_str(), list.len()));
        for i in list {
            let loc = if i.line > 0 {
                format!("{}:{}:{}", i.file, i.line, i.col.max(1))
            } else {
                i.file.clone()
            };
            let sym = i
                .symbol
                .as_deref()
                .map(|s| format!(" {s}"))
                .unwrap_or_default();
            out.push_str(&format!(
                "  {loc}{sym}  {}  {}\n",
                i.confidence.as_str(),
                i.reason
            ));
        }
        out.push('\n');
    }
    let errors = v.error_count();
    let warnings = v.issues.len() - errors;
    out.push_str(&format!(
        "{} issue{} ({} error{}, {} warning{}) in {} file{}",
        v.issues.len(),
        plural(v.issues.len()),
        errors,
        plural(errors),
        warnings,
        plural(warnings),
        a.files,
        plural(a.files),
    ));
    if v.hidden_low > 0 {
        out.push_str(&format!(", {} low-confidence hidden", v.hidden_low));
    }
    out.push('\n');
    out
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// JSON report with a schema version. Fields are only added within a major version (SPEC section 10).
pub fn json(a: &Analysis, v: &Visible) -> String {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for i in &v.issues {
        *counts.entry(i.code.as_str()).or_default() += 1;
    }
    let issues: Vec<serde_json::Value> = v
        .issues
        .iter()
        .map(|i| {
            serde_json::json!({
                "code": i.code.as_str(),
                "severity": i.severity.as_str(),
                "confidence": i.confidence.as_str(),
                "file": i.file,
                "line": i.line,
                "col": i.col,
                "endLine": i.end_line,
                "symbol": i.symbol,
                "reason": i.reason,
                "related": i.related,
            })
        })
        .collect();
    let warnings: Vec<serde_json::Value> = a
        .warnings
        .iter()
        .map(|w| serde_json::json!({ "file": w.file, "message": w.message }))
        .collect();
    let doc = serde_json::json!({
        "schemaVersion": 1,
        "tool": "deadgraph",
        "files": a.files,
        "entries": { "production": a.production_entries, "test": a.test_entries },
        "counts": { "shown": v.issues.len(), "hiddenLow": v.hidden_low, "byCode": counts },
        "issues": issues,
        "warnings": warnings,
    });
    let mut s = serde_json::to_string_pretty(&doc).unwrap_or_else(|_| "{}".into());
    s.push('\n');
    s
}

/// GitHub Actions workflow commands, shown as annotations on the pull request.
pub fn github(a: &Analysis, v: &Visible) -> String {
    let mut out = String::new();
    for i in &v.issues {
        let level = match i.severity {
            Severity::Error => "error",
            Severity::Warn => "warning",
        };
        let line = i.line.max(1);
        let col = i.col.max(1);
        let msg = escape_workflow(&format!(
            "{}{}: {}",
            i.code.as_str(),
            i.symbol
                .as_deref()
                .map(|s| format!(" {s}"))
                .unwrap_or_default(),
            i.reason
        ));
        out.push_str(&format!(
            "::{level} file={},line={line},col={col},title=deadgraph::{msg}\n",
            escape_prop(&i.file)
        ));
    }
    for w in &a.warnings {
        if let Some(f) = &w.file {
            out.push_str(&format!(
                "::notice file={},title=deadgraph::{}\n",
                escape_prop(f),
                escape_workflow(&w.message)
            ));
        }
    }
    out
}

fn escape_workflow(s: &str) -> String {
    s.replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

fn escape_prop(s: &str) -> String {
    escape_workflow(s).replace(':', "%3A").replace(',', "%2C")
}

/// Used by the CLI to pick an exit code from the visible issues.
pub fn exit_code(v: &Visible) -> i32 {
    if v.error_count() > 0 { 1 } else { 0 }
}

/// Keeps `Issue` in the public surface for callers that build their own reports.
pub fn describe(i: &Issue) -> String {
    format!("{} {} {}", i.code, i.file, i.confidence.as_str())
}
