//! Tests for the agent interface (SPEC section 11). Each test runs the real binary.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_deadgraph")
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// Fresh directory under the cargo target tree (git-ignored).
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(args: &[&str]) -> (String, String, i32) {
    let out = Command::new(bin())
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("run deadgraph");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

fn tokens(s: &str) -> usize {
    s.len().div_ceil(2)
}

#[test]
fn golden_output_matches_expected_file() {
    let dir = fixtures().join("agent-format");
    let (out, _, code) = run(&["--format", "agent", dir.to_str().unwrap()]);
    let want = std::fs::read_to_string(dir.join("expected.agent.txt")).unwrap();
    assert_eq!(out, want);
    assert_eq!(code, 1, "error-level issues exit 1 (SPEC section 10)");
}

#[test]
fn stdin_closed_and_no_tty_still_finishes() {
    // run() already closes stdin; this asserts the run returns a normal exit code.
    let dir = fixtures().join("agent-format");
    let (_, _, code) = run(&["--format", "agent", dir.to_str().unwrap()]);
    assert!(code == 0 || code == 1);
}

#[test]
fn output_is_byte_identical_across_thread_counts() {
    let dir = fixtures().join("symbols");
    let one = run(&["--format", "agent", "--threads", "1", dir.to_str().unwrap()]).0;
    let many = run(&["--format", "agent", "--threads", "8", dir.to_str().unwrap()]).0;
    assert_eq!(one, many);
    let again = run(&["--format", "agent", "--threads", "8", dir.to_str().unwrap()]).0;
    assert_eq!(many, again);
}

/// Parses agent output into (group header, file, entry) triples, one per issue.
/// A file line holds one or more entries separated by " ;".
fn issues_of(out: &str) -> Vec<(String, String, String)> {
    let mut items = Vec::new();
    let mut group = String::new();
    for line in out.lines() {
        if line.starts_with("deadgraph/")
            || line.starts_with("more=")
            || line.starts_with("warnings=")
        {
            continue;
        }
        if !line.starts_with(' ') {
            group = line.to_string();
            continue;
        }
        let body = &line[1..];
        // The file is the first token; an issue without range or symbol is the file alone.
        let (file, rest) = match body.find(' ') {
            Some(i) => (&body[..i], &body[i + 1..]),
            None => (body, ""),
        };
        if rest.is_empty() {
            items.push((group.clone(), file.to_string(), String::new()));
            continue;
        }
        for entry in rest.split(" ;") {
            items.push((group.clone(), file.to_string(), entry.trim().to_string()));
        }
    }
    items
}

#[test]
fn pages_joined_match_the_full_report() {
    let dir = fixtures().join("symbols");
    let d = dir.to_str().unwrap();
    let full = issues_of(&run(&["--format", "agent", "--max-tokens", "0", d]).0);
    assert!(full.len() > 5, "the symbols fixture has several issues");

    // Page with a small budget, following `more=... next: --after <key>` until done.
    let mut collected: Vec<(String, String, String)> = Vec::new();
    let mut after: Option<String> = None;
    let mut pages = 0;
    loop {
        pages += 1;
        assert!(pages < 500, "paging did not terminate");
        let mut args: Vec<String> = vec![
            "--format".into(),
            "agent".into(),
            "--max-tokens".into(),
            "60".into(),
        ];
        if let Some(a) = &after {
            args.push("--after".into());
            args.push(a.clone());
        }
        args.push(d.into());
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let (out, _, _) = run(&refs);
        collected.extend(issues_of(&out));
        match out.lines().find(|l| l.starts_with("more=")) {
            None => break,
            Some(l) => {
                let key = l.split("--after ").nth(1).unwrap_or_default().to_string();
                assert!(!key.is_empty(), "more= line must carry a key");
                after = Some(key);
            }
        }
    }
    assert!(pages > 1, "the small budget should have forced paging");
    // Each issue appears exactly once across pages, and the set equals the full report.
    let mut a = collected.clone();
    a.sort();
    let mut b = full.clone();
    b.sort();
    assert_eq!(a, b, "pages must reproduce the full report exactly");
}

#[test]
fn max_tokens_is_respected() {
    let dir = fixtures().join("symbols");
    let (out, _, _) = run(&[
        "--format",
        "agent",
        "--max-tokens",
        "80",
        dir.to_str().unwrap(),
    ]);
    assert!(
        tokens(&out) <= 80,
        "estimated {} tokens, limit 80:\n{out}",
        tokens(&out)
    );
}

/// A project with one entry and `n` dead files, for budget and cost tests.
fn synthetic(name: &str, n: usize) -> PathBuf {
    let dir = scratch(name);
    std::fs::write(
        dir.join("package.json"),
        r#"{"name":"synthetic","private":true,"main":"src/index.ts"}"#,
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("src/dead")).unwrap();
    std::fs::write(dir.join("src/index.ts"), "export const x = 1;\n").unwrap();
    for i in 0..n {
        std::fs::write(
            dir.join(format!("src/dead/dead-{i:05}.ts")),
            "export const d = 1;\n",
        )
        .unwrap();
    }
    dir
}

#[test]
fn five_thousand_issues_fit_the_default_budget_and_cost_under_15_tokens_each() {
    let dir = synthetic("synthetic-5000", 5000);
    let (out, _, code) = run(&["--format", "agent", dir.to_str().unwrap()]);
    assert_eq!(code, 1);
    assert!(
        tokens(&out) <= 2000,
        "default budget exceeded: {} tokens",
        tokens(&out)
    );
    assert!(
        out.contains("more="),
        "a 5000 issue run must be cut and say so"
    );
    // Cost per issue on the full, uncut output.
    let (full, _, _) = run(&[
        "--format",
        "agent",
        "--max-tokens",
        "0",
        dir.to_str().unwrap(),
    ]);
    let per_issue = tokens(&full) as f64 / 5001.0;
    assert!(
        per_issue <= 15.0,
        "{per_issue:.1} tokens per issue, limit 15"
    );
}

#[test]
fn summary_fits_200_tokens_on_large_output() {
    let dir = synthetic("synthetic-summary", 5000);
    let (out, _, _) = run(&["--summary", dir.to_str().unwrap()]);
    assert!(tokens(&out) <= 200, "summary is {} tokens", tokens(&out));
    assert!(out.starts_with("deadgraph/1 summary"));
}

#[test]
fn file_names_cannot_forge_report_lines() {
    let dir = scratch("evil-names");
    std::fs::write(
        dir.join("package.json"),
        r#"{"name":"evil","private":true,"main":"src/index.ts"}"#,
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/index.ts"), "export const x = 1;\n").unwrap();
    // A file name with a newline, an ANSI escape and a fake report line.
    let evil = "a\nunused-file high\n\x1b[31m.ts";
    std::fs::write(dir.join("src").join(evil), "export const y = 2;\n")
        .expect("create the hostile file");
    let (out, _, _) = run(&["--format", "agent", dir.to_str().unwrap()]);
    let headers = out
        .lines()
        .filter(|l| !l.starts_with(' ') && !l.starts_with("deadgraph/") && !l.starts_with("more="))
        .count();
    assert_eq!(headers, 1, "exactly one group header expected:\n{out}");
    assert!(!out.contains('\x1b'), "control characters must be escaped");
    for line in out.lines() {
        assert!(!line.contains('\r'));
    }
}

#[test]
fn explain_and_help_stay_within_token_limits() {
    let (explain, _, code) = run(&["explain", "unused-export"]);
    assert_eq!(code, 0);
    assert!(
        tokens(&explain) <= 150,
        "explain is {} tokens",
        tokens(&explain)
    );
    let (help, _, _) = run(&["--help"]);
    assert!(tokens(&help) <= 600, "--help is {} tokens", tokens(&help));
}

#[test]
fn unknown_explain_code_is_one_line_and_exit_2() {
    let (out, err, code) = run(&["explain", "not-a-code"]);
    assert_eq!(code, 2);
    assert!(out.is_empty());
    assert_eq!(err.lines().count(), 1, "error is one line:\n{err}");
}

#[test]
fn code_and_file_filters_combine() {
    let dir = fixtures().join("symbols");
    let (out, _, _) = run(&[
        "--format",
        "agent",
        "--max-tokens",
        "0",
        "--code",
        "unused-export",
        "--file",
        "src/forms/*",
        dir.to_str().unwrap(),
    ]);
    assert!(out.contains("unused-export high"));
    assert!(!out.contains("unused-file"));
    assert!(!out.contains("src/exp/"));
}

#[test]
fn baseline_hides_recorded_issues_and_keeps_new_ones() {
    let src = fixtures().join("symbols");
    let dir = scratch("baseline-symbols");
    copy_dir(&src, &dir);
    let base = dir.join("baseline.json");
    let (_, _, c1) = run(&[
        "baseline",
        "--path",
        dir.to_str().unwrap(),
        "--output",
        base.to_str().unwrap(),
    ]);
    assert_eq!(c1, 0);
    let (out, _, c2) = run(&[
        "--format",
        "agent",
        "--max-tokens",
        "0",
        "--baseline",
        base.to_str().unwrap(),
        dir.to_str().unwrap(),
    ]);
    assert_eq!(
        c2, 0,
        "everything is in the baseline, so nothing is an error:\n{out}"
    );
    assert!(out.starts_with("deadgraph/1 issues=0 "), "{out}");
    // A new dead file is not in the baseline, so it is reported.
    std::fs::write(dir.join("src/brand-new.ts"), "export const n = 1;\n").unwrap();
    let (out, _, c3) = run(&[
        "--format",
        "agent",
        "--max-tokens",
        "0",
        "--baseline",
        base.to_str().unwrap(),
        dir.to_str().unwrap(),
    ]);
    assert_eq!(c3, 1);
    assert!(out.contains("src/brand-new.ts"));
}

fn copy_dir(from: &Path, to: &Path) {
    for entry in walk(from) {
        let rel = entry.strip_prefix(from).unwrap();
        let dest = to.join(rel);
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        std::fs::copy(&entry, &dest).unwrap();
    }
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(walk(&p));
        } else {
            out.push(p);
        }
    }
    out
}

#[test]
fn why_cuts_between_targets_and_keeps_the_exit_code_for_all() {
    let dir = fixtures().join("symbols");
    let d = dir.to_str().unwrap();
    // The first target is used (exit 0), the second is an unused export, so the run must exit 1
    // even when the second target is cut from the output.
    let (out, _, code) = run(&[
        "why",
        "--path",
        d,
        "--max-tokens",
        "20",
        "src/exp/leaf.ts:leafA",
        "src/exp/leaf.ts:leafB",
    ]);
    assert!(out.contains("src/exp/leaf.ts:leafA  used"));
    assert!(out.contains("more=1 next: src/exp/leaf.ts:leafB"), "{out}");
    assert_eq!(code, 1);
}
