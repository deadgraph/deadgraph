//! `deadgraph init`: a suggested `deadgraph.json` built from what the analysis finds.
//! The text is JSON with comments, so the reader can check each line before keeping it.

use std::path::Path;

use crate::analyze::{Options, analyze};
use crate::error::Error;
use crate::{manifest, nest};

/// Suggested config text for the project at `root`. Nothing is written here.
pub fn suggest(root: &Path) -> Result<String, Error> {
    let opts = Options {
        root: root.to_path_buf(),
        ..Default::default()
    };
    let (entries, nest_on) = match analyze(&opts) {
        Ok(a) => (a.production_entries.clone(), a.nest_active),
        // With no entry found, the analysis refuses to run. The suggestion is still useful.
        Err(Error::NoEntries(_)) => {
            let packages = manifest::discover(root)?;
            (Vec::new(), nest::detect(&packages))
        }
        Err(e) => return Err(e),
    };
    Ok(text(&entries, nest_on))
}

/// The config text for the given entries. Exposed for tests.
pub fn text(entries: &[String], nest_on: bool) -> String {
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str("  // Written by `deadgraph init`. Check every line before you commit it.\n");
    out.push_str("  \"$schema\": \"./node_modules/deadgraph/schema.json\",\n\n");
    out.push_str("  // Entry files found by the analysis. Remove any that are wrong, and add any that are missing.\n");
    if entries.is_empty() {
        out.push_str("  // No entry was found. Add the files that start your program, such as src/index.ts.\n");
        out.push_str("  \"entry\": [],\n");
    } else {
        out.push_str("  \"entry\": [\n");
        for (i, e) in entries.iter().enumerate() {
            let comma = if i + 1 < entries.len() { "," } else { "" };
            out.push_str(&format!(
                "    {}{comma}\n",
                serde_json::to_string(e).unwrap_or_else(|_| "\"\"".into())
            ));
        }
        out.push_str("  ],\n");
    }
    if nest_on {
        out.push_str("\n  // NestJS rules. \"auto\" is on when @nestjs/core is in package.json.\n");
        out.push_str("  \"frameworks\": {\n    \"nestjs\": \"auto\"\n  },\n");
    }
    out.push_str("\n  // Glob patterns of files to analyse but never report, and package names never reported.\n");
    out.push_str("  \"ignore\": [],\n");
    out.push_str("  \"ignoreDependencies\": [],\n");
    out.push_str("\n  // Severity per code: \"error\", \"warn\" or \"off\". Example: \"unused-export\": \"warn\".\n");
    out.push_str("  \"rules\": {},\n");
    out.push_str("\n  // true ignores test files and test-only code.\n");
    out.push_str("  \"production\": false\n");
    out.push_str("}\n");
    out
}
