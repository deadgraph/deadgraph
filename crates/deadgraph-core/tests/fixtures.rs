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
    if let Some(issues) = expected.get("issues").and_then(Value::as_array) {
        // Expected: {code, file, confidence, symbol?, line?}. Only present keys are compared.
        let render = |v: &Value| -> String { v.to_string() };
        let want: BTreeSet<String> = issues.iter().map(render).collect();
        let mut got: BTreeSet<String> = BTreeSet::new();
        for i in &analysis.issues {
            let mut obj = serde_json::Map::new();
            obj.insert("code".into(), Value::String(i.code.as_str().into()));
            obj.insert("file".into(), Value::String(i.file.clone()));
            obj.insert(
                "confidence".into(),
                Value::String(i.confidence.as_str().into()),
            );
            obj.insert(
                "symbol".into(),
                i.symbol.clone().map(Value::String).unwrap_or(Value::Null),
            );
            obj.insert("line".into(), Value::from(i.line));
            // Compare only the keys each expected item uses.
            let projected: BTreeSet<String> = issues
                .iter()
                .filter(|e| e.get("code") == obj.get("code") && e.get("file") == obj.get("file"))
                .map(|e| {
                    let mut o = serde_json::Map::new();
                    for k in e
                        .as_object()
                        .map(|m| m.keys().cloned().collect::<Vec<_>>())
                        .unwrap_or_default()
                    {
                        if let Some(v) = obj.get(&k) {
                            o.insert(k, v.clone());
                        }
                    }
                    Value::Object(o).to_string()
                })
                .collect();
            got.extend(projected.into_iter().filter(|p| {
                // Keep only projections of an issue that matches this analysis issue.
                let v: Value = serde_json::from_str(p).unwrap();
                v.get("code").and_then(Value::as_str) == Some(i.code.as_str())
                    && v.get("file").and_then(Value::as_str) == Some(i.file.as_str())
            }));
        }
        let missing: Vec<&String> = want.iter().filter(|w| !got.contains(*w)).collect();
        let extra: Vec<&String> = got.iter().filter(|g| !want.contains(*g)).collect();
        if !missing.is_empty() || !extra.is_empty() {
            errors.push(format!(
                "issues differ:\n  missing (expected, not reported): {missing:#?}\n  extra (reported, not expected): {extra:#?}\n  all reported: {:#?}",
                analysis.issues.iter().map(|i| format!("{} {} {:?} {}", i.code, i.file, i.symbol, i.confidence.as_str())).collect::<Vec<_>>()
            ));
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
