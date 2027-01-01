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

/// Rank used to sort issues for the agent format: higher confidence first,
/// then code order (SPEC section 3), tag, path, line, symbol.
fn conf_rank(c: Confidence) -> u8 {
    match c {
        Confidence::High => 0,
        Confidence::Medium => 1,
        Confidence::Low => 2,
    }
}

fn code_rank(c: Code) -> usize {
    Code::ALL.iter().position(|x| *x == c).unwrap_or(usize::MAX)
}

/// Escapes one field of agent output so that no value can create a new line,
/// a new field, or a control sequence (SPEC section 11, "Chống chèn dòng").
pub fn escape_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let bad = ch.is_control()
            || matches!(ch, ' ' | ';' | '<' | '%' | '\\' | '|')
            || ('\u{202A}'..='\u{202E}').contains(&ch)
            || ('\u{2066}'..='\u{2069}').contains(&ch);
        if bad {
            let mut buf = [0u8; 4];
            for b in ch.encode_utf8(&mut buf).bytes() {
                out.push_str(&format!("%{b:02X}"));
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Sort key and `--after` token. Lexicographic order equals the report order.
pub fn issue_key(i: &Issue) -> String {
    format!(
        "{}.{:02}.{}.{}.{:08}.{}",
        conf_rank(i.confidence),
        code_rank(i.code),
        escape_field(i.tag.unwrap_or("-")),
        escape_field(&i.file),
        i.line,
        escape_field(i.symbol.as_deref().unwrap_or("")),
    )
}

/// Estimated tokens for a string: one token per two bytes, rounded up (SPEC section 11).
pub fn estimate_tokens(s: &str) -> usize {
    s.len().div_ceil(2)
}

pub const DEFAULT_AGENT_TOKENS: usize = 2000;
pub const SUMMARY_TOKENS: usize = 200;
/// Reserved for the closing `more=` line when output is cut.
const FOOTER_TOKENS: usize = 40;

#[derive(Debug, Clone, Default)]
pub struct AgentOptions {
    /// Token ceiling. 0 means no limit.
    pub max_tokens: usize,
    /// Resume after this key (as printed by a previous run's `more=` line).
    pub after: Option<String>,
}

/// The agent format: grouped, line-oriented, with a token budget and resumable paging.
pub fn agent(a: &Analysis, v: &Visible, opts: &AgentOptions) -> String {
    let total = v.issues.len();
    let mut keyed: Vec<(String, &Issue)> = v.issues.iter().map(|i| (issue_key(i), *i)).collect();
    keyed.sort_by(|x, y| x.0.cmp(&y.0));
    let candidates: Vec<&(String, &Issue)> = keyed
        .iter()
        .filter(|(k, _)| opts.after.as_deref().is_none_or(|after| k.as_str() > after))
        .collect();

    let limit = opts.max_tokens;
    let budget_for_body = |used: usize| limit == 0 || used <= limit;
    let mut body = String::new();
    let mut used = estimate_tokens("deadgraph/1 issues=0000 shown=0000 hidden_low=0000\n");
    if !a.warnings.is_empty() && total > 0 {
        used += estimate_tokens(&format!("warnings={}\n", a.warnings.len()));
    }
    let reserve = if limit == 0 { 0 } else { FOOTER_TOKENS };

    let mut shown = 0usize;
    let mut last_key: Option<&str> = None;
    let mut cur_group: Option<(Confidence, Code, Option<&'static str>)> = None;
    let mut cur_file: Option<&str> = None;
    for (key, issue) in candidates.iter().map(|c| (&c.0, c.1)) {
        let group = (issue.confidence, issue.code, issue.tag);
        let mut piece = String::new();
        if cur_group != Some(group) {
            piece.push('\n');
            piece.push_str(issue.code.as_str());
            piece.push(' ');
            piece.push_str(issue.confidence.as_str());
            if let Some(t) = issue.tag {
                piece.push(' ');
                piece.push_str(t);
            }
            piece.push('\n');
            piece.push(' ');
            piece.push_str(&escape_field(&issue.file));
        } else if cur_file != Some(issue.file.as_str()) {
            piece.push('\n');
            piece.push(' ');
            piece.push_str(&escape_field(&issue.file));
        } else {
            piece.push_str(" ;");
        }
        piece.push_str(&entry_text(issue));
        let cost = estimate_tokens(&piece);
        // Always print at least one issue, so that paging with --after cannot stall.
        if limit != 0 && shown > 0 && !budget_for_body(used + cost + reserve) {
            break;
        }
        used += cost;
        body.push_str(&piece);
        shown += 1;
        last_key = Some(key);
        cur_group = Some(group);
        cur_file = Some(issue.file.as_str());
    }

    let mut out = format!(
        "deadgraph/1 issues={total} shown={shown} hidden_low={}\n",
        v.hidden_low
    );
    if total > 0 && !a.warnings.is_empty() {
        out.push_str(&format!("warnings={}\n", a.warnings.len()));
    }
    out.push_str(body.trim_start_matches('\n'));
    let remaining = candidates.len() - shown;
    if remaining > 0 {
        let k = last_key.unwrap_or("");
        out.push_str(&format!("\nmore={remaining} next: --after {k}"));
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// `range symbol < related` for one issue, without the file.
fn entry_text(i: &Issue) -> String {
    let mut s = String::new();
    if i.code != Code::UnusedFile && i.line > 0 {
        s.push(' ');
        if i.end_line > i.line {
            s.push_str(&format!("{}-{}", i.line, i.end_line));
        } else {
            s.push_str(&i.line.to_string());
        }
    }
    if let Some(sym) = &i.symbol {
        s.push(' ');
        s.push_str(&escape_field(sym));
    }
    if let Some(rel) = &i.related {
        s.push_str(" < ");
        s.push_str(&escape_field(rel));
    }
    s
}

/// `--summary`: counts per code, confidence and tag, with the top folders.
pub fn summary(v: &Visible, max_tokens: usize) -> String {
    type Folders = BTreeMap<String, usize>;
    let mut groups: BTreeMap<(usize, usize, String), (usize, Folders)> = BTreeMap::new();
    for i in &v.issues {
        let key = (
            code_rank(i.code),
            conf_rank(i.confidence) as usize,
            i.tag.unwrap_or("").to_string(),
        );
        let e = groups.entry(key).or_default();
        e.0 += 1;
        let dir = i
            .file
            .rsplit_once('/')
            .map(|(d, _)| d.to_string())
            .unwrap_or_else(|| ".".into());
        *e.1.entry(dir).or_default() += 1;
    }
    let mut out = format!(
        "deadgraph/1 summary issues={} hidden_low={}\n",
        v.issues.len(),
        v.hidden_low
    );
    let mut used = estimate_tokens(&out);
    for ((cr, conf, tag), (count, dirs)) in &groups {
        let mut top: Vec<(&String, &usize)> = dirs.iter().collect();
        top.sort_by(|x, y| y.1.cmp(x.1).then(x.0.cmp(y.0)));
        let folders: Vec<String> = top
            .iter()
            .take(3)
            .map(|(d, c)| format!("{}={c}", escape_field(d)))
            .collect();
        let more = dirs.len().saturating_sub(3);
        let mut line = format!(
            "{} {} ",
            Code::ALL[*cr].as_str(),
            ["high", "medium", "low"][*conf]
        );
        if !tag.is_empty() {
            line.push_str(tag);
            line.push(' ');
        }
        line.push_str(&count.to_string());
        line.push(' ');
        line.push_str(&folders.join(","));
        if more > 0 {
            line.push_str(&format!(",+{more}"));
        }
        line.push('\n');
        let cost = estimate_tokens(&line);
        if max_tokens != 0 && used + cost > max_tokens {
            out.push_str("more groups: use --format agent with --max-tokens\n");
            break;
        }
        used += cost;
        out.push_str(&line);
    }
    out
}

/// Keeps only the issues that pass the filters. Applied before every format.
pub fn filter(v: &mut Visible, codes: Option<&[Code]>, file: Option<&globset::GlobMatcher>) {
    v.issues.retain(|i| {
        codes.is_none_or(|c| c.contains(&i.code)) && file.is_none_or(|g| g.is_match(&i.file))
    });
}

/// Keeps only the issues inside one folder, for `--workspace`. `dir` has `/` separators.
pub fn in_dir(v: &mut Visible, dir: &str) {
    let prefix = format!("{dir}/");
    v.issues
        .retain(|i| i.file == dir || i.file.starts_with(&prefix));
}

/// Removes issues recorded in a baseline (matched by code, path and symbol, not line).
pub fn apply_baseline(
    v: &mut Visible,
    known: &std::collections::BTreeSet<(String, String, String)>,
) {
    v.issues.retain(|i| !known.contains(&i.fingerprint()));
}
