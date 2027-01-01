//! Baselines: record current issues, then report only new ones (SPEC section 10).
//! Identity is code, path and symbol. Line numbers are not used, so adding a
//! line above an issue does not make it new.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::error::Error;
use crate::report::Visible;

pub type Key = (String, String, String);

/// Builds the baseline document from the visible issues, sorted and de-duplicated.
pub fn document(v: &Visible) -> String {
    let set: BTreeSet<Key> = v.issues.iter().map(|i| i.fingerprint()).collect();
    let items: Vec<Value> = set
        .iter()
        .map(|(code, file, symbol)| json!({ "code": code, "file": file, "symbol": symbol }))
        .collect();
    let doc = json!({ "version": 1, "issues": items });
    let mut s = serde_json::to_string_pretty(&doc).unwrap_or_else(|_| "{}".into());
    s.push('\n');
    s
}

/// Parses a baseline file. Unknown or malformed files are a configuration error.
pub fn parse(text: &str) -> Result<BTreeSet<Key>, Error> {
    let v: Value =
        serde_json::from_str(text).map_err(|e| Error::Config(format!("baseline: {e}")))?;
    let version = v.get("version").and_then(Value::as_u64);
    if version != Some(1) {
        return Err(Error::Config("baseline: unsupported version".into()));
    }
    let mut out = BTreeSet::new();
    for item in v
        .get("issues")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let get = |k: &str| item.get(k).and_then(Value::as_str).map(String::from);
        match (get("code"), get("file"), get("symbol")) {
            (Some(c), Some(f), Some(s)) => {
                out.insert((c, f, s));
            }
            _ => {
                return Err(Error::Config(
                    "baseline: each issue needs code, file and symbol".into(),
                ));
            }
        }
    }
    Ok(out)
}
