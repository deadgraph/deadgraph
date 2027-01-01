//! Runs every directory under `fixtures/` and compares the result with its
//! `expected.json`. Matching is exact in both directions: a missing or an
//! extra item fails the test. Only the keys present in `expected.json` are
//! compared, so a fixture can be checked phase by phase.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use deadgraph_core::{Options, analyze};
use serde_json::Value;

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn strings(v: &Value) -> BTreeSet<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

fn run_fixture(dir: &Path) -> Result<(), String> {
    let expected_path = dir.join("expected.json");
    let expected: Value = serde_json::from_str(
        &std::fs::read_to_string(&expected_path)
            .map_err(|e| format!("{}: {e}", expected_path.display()))?,
    )
    .map_err(|e| format!("{}: {e}", expected_path.display()))?;
    let analysis = analyze(&Options {
        root: dir.to_path_buf(),
        ..Default::default()
    })
    .map_err(|e| format!("analyze failed: {e}"))?;
    let mut errors = Vec::new();

    if expected.get("entries").is_some() {
        let got: BTreeSet<String> = analysis.production_entries.iter().cloned().collect();
        let want = strings(&expected["entries"]);
        if got != want {
            errors.push(format!(
                "entries differ:\n  missing: {:?}\n  extra: {:?}",
                want.difference(&got).collect::<Vec<_>>(),
                got.difference(&want).collect::<Vec<_>>()
            ));
        }
    }
    if expected.get("testEntries").is_some() {
        let got: BTreeSet<String> = analysis.test_entries.iter().cloned().collect();
        let want = strings(&expected["testEntries"]);
        if got != want {
            errors.push(format!(
                "testEntries differ:\n  missing: {:?}\n  extra: {:?}",
                want.difference(&got).collect::<Vec<_>>(),
                got.difference(&want).collect::<Vec<_>>()
            ));
        }
    }
    if expected.get("files").is_some() {
        let got: BTreeSet<String> = analysis.graph.files.iter().map(|f| f.rel.clone()).collect();
        let want = strings(&expected["files"]);
        if got != want {
            errors.push(format!(
                "files differ:\n  missing: {:?}\n  extra: {:?}",
                want.difference(&got).collect::<Vec<_>>(),
                got.difference(&want).collect::<Vec<_>>()
            ));
        }
    }
    // Each listed text must appear in some warning message.
    if let Some(texts) = expected.get("warnings").and_then(Value::as_array) {
        for t in texts.iter().filter_map(Value::as_str) {
            if !analysis.warnings.iter().any(|w| w.message.contains(t)) {
                errors.push(format!(
                    "no warning contains {t:?}; got {:?}",
                    analysis
                        .warnings
                        .iter()
                        .map(|w| w.message.clone())
                        .collect::<Vec<_>>()
                ));
            }
        }
    }
    if let Some(items) = expected.get("issues").and_then(Value::as_array) {
        let codes: Option<BTreeSet<String>> = expected.get("codes").map(strings);
        let actual: Vec<&deadgraph_core::Issue> = analysis
            .issues
            .iter()
            .filter(|i| codes.as_ref().is_none_or(|c| c.contains(i.code.as_str())))
            .filter(|i| i.confidence >= analysis.min_confidence)
            .collect();
        let mut matched = vec![false; actual.len()];
        let mut missing = Vec::new();
        for want in items {
            let code = want["code"].as_str().unwrap_or_default();
            let file = want["file"].as_str().unwrap_or_default();
            let symbol = want.get("symbol").and_then(Value::as_str);
            let found = actual.iter().enumerate().find(|(k, i)| {
                !matched[*k]
                    && i.code.as_str() == code
                    && i.file == file
                    && i.symbol.as_deref() == symbol
            });
            match found {
                Some((k, i)) => {
                    matched[k] = true;
                    if let Some(conf) = want.get("confidence").and_then(Value::as_str)
                        && i.confidence.as_str() != conf
                    {
                        errors.push(format!(
                            "{code} {file} {symbol:?}: confidence {} expected {conf}",
                            i.confidence.as_str()
                        ));
                    }
                    if let Some(line) = want.get("line").and_then(Value::as_u64)
                        && u64::from(i.line) != line
                    {
                        errors.push(format!(
                            "{code} {file} {symbol:?}: line {} expected {line}",
                            i.line
                        ));
                    }
                    if let Some(rel) = want.get("related").and_then(Value::as_str)
                        && i.related.as_deref() != Some(rel)
                    {
                        errors.push(format!(
                            "{code} {file} {symbol:?}: related {:?} expected {rel}",
                            i.related
                        ));
                    }
                }
                None => missing.push(format!("{code} {file} {symbol:?}")),
            }
        }
        let extra: Vec<String> = actual
            .iter()
            .enumerate()
            .filter(|(k, _)| !matched[*k])
            .map(|(_, i)| {
                format!(
                    "{} {} {:?} {}",
                    i.code,
                    i.file,
                    i.symbol,
                    i.confidence.as_str()
                )
            })
            .collect();
        if !missing.is_empty() {
            errors.push(format!(
                "expected but not reported:\n  {}",
                missing.join("\n  ")
            ));
        }
        if !extra.is_empty() {
            errors.push(format!(
                "reported but not expected:\n  {}",
                extra.join("\n  ")
            ));
        }
    }
    if let Some(why) = expected.get("why").and_then(Value::as_object) {
        for (target, want) in why {
            let got = deadgraph_core::why(&analysis, target);
            let want: Option<Vec<String>> = want.as_array().map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect()
            });
            if got != want {
                errors.push(format!("why {target}: got {got:?}, expected {want:?}"));
            }
        }
    }
    if let Some(map) = expected.get("whyExport").and_then(Value::as_object) {
        for (target, want) in map {
            let (file, name) = target.rsplit_once(':').unwrap_or((target.as_str(), ""));
            let (_, status) = deadgraph_core::why_export(&analysis, file, name);
            if status.as_str() != want.as_str().unwrap_or_default() {
                errors.push(format!(
                    "whyExport {target}: got {}, expected {want}",
                    status.as_str()
                ));
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

#[test]
fn all_fixtures_match_expected() {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(fixtures_dir())
        .expect("fixtures directory")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("expected.json").is_file())
        .collect();
    dirs.sort();
    assert!(!dirs.is_empty(), "no fixtures found");
    let mut failures = Vec::new();
    for dir in &dirs {
        if let Err(e) = run_fixture(dir) {
            failures.push(format!(
                "== {}\n{e}",
                dir.file_name().unwrap().to_string_lossy()
            ));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n\n"));
}
