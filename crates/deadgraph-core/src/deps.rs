//! Dependency checks: `unused-dependency` and `unlisted-dependency` (SPEC section 11).

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use crate::adapter::resolve::{is_bare, package_name};
use crate::config::Config;
use crate::graph::{Graph, Target};
use crate::issue::{Code, Confidence, Issue};
use crate::manifest::Package;

/// Packages that NestJS loads implicitly. Used only when NestJS is active.
/// Each one is loaded by the framework or by decorators, so no import shows it.
pub const NEST_IMPLICIT: [&str; 4] = [
    "reflect-metadata",
    "class-validator",
    "class-transformer",
    "@nestjs/platform-express",
];

/// Common binaries whose package name differs from the command name. Used when
/// node_modules is not installed, so the bin's owner cannot be read from disk.
/// Covers the tools most projects run from scripts. Not exhaustive.
pub const KNOWN_BINS: &[(&str, &str)] = &[
    ("tsc", "typescript"),
    ("tsx", "tsx"),
    ("ts-node", "ts-node"),
    ("nest", "@nestjs/cli"),
    ("playwright", "@playwright/test"),
    ("changeset", "@changesets/cli"),
    ("biome", "@biomejs/biome"),
    ("drizzle-kit", "drizzle-kit"),
    ("svelte-kit", "@sveltejs/kit"),
    ("vitest", "vitest"),
    ("jest", "jest"),
    ("eslint", "eslint"),
    ("prettier", "prettier"),
    ("next", "next"),
    ("vite", "vite"),
    ("tailwindcss", "tailwindcss"),
    ("cypress", "cypress"),
    ("knex", "knex"),
    ("prisma", "prisma"),
    ("turbo", "turbo"),
    ("esbuild", "esbuild"),
    ("rollup", "rollup"),
    ("webpack", "webpack"),
    ("astro", "astro"),
    ("nodemon", "nodemon"),
    ("concurrently", "concurrently"),
    ("cross-env", "cross-env"),
    ("rimraf", "rimraf"),
    ("husky", "husky"),
    ("lerna", "lerna"),
];

/// Config files: a root-level `*.config.*`, `.*rc*`, or `knexfile`.
pub fn is_config_file(rel: &str) -> bool {
    if rel.contains('/') {
        return false;
    }
    let name = rel;
    name.contains(".config.")
        || name.starts_with('.') && name.contains("rc")
        || name.starts_with("knexfile")
}

/// Command names in a script: first word of each command, skipping env assignments and runners.
pub fn script_bins(script: &str) -> Vec<String> {
    let mut out = Vec::new();
    for segment in script.split(['&', '|', ';']) {
        let words: Vec<&str> = segment.split_whitespace().collect();
        let mut i = 0;
        while i < words.len() && words[i].contains('=') && !words[i].starts_with('-') {
            i += 1;
        }
        if i >= words.len() {
            continue;
        }
        let mut w = words[i];
        if matches!(w, "npx" | "bunx" | "pnpm" | "yarn" | "npm" | "bun") {
            i += 1;
            while i < words.len()
                && (words[i].starts_with('-') || matches!(words[i], "exec" | "run" | "dlx"))
            {
                i += 1;
            }
            if i >= words.len() {
                continue;
            }
            w = words[i];
        }
        out.push(w.trim_start_matches("./").to_string());
    }
    out
}

pub struct DepOutput {
    pub issues: Vec<Issue>,
    pub warnings: Vec<String>,
}

pub fn analyze(
    g: &Graph,
    packages: &[Package],
    alive_prod: &[bool],
    root: &Path,
    cfg: &Config,
    nest_active: bool,
) -> DepOutput {
    let mut warnings = Vec::new();
    let has_node_modules = root.join("node_modules").is_dir();
    let workspace_names: HashSet<String> = packages.iter().filter_map(|p| p.name.clone()).collect();
    let ws_dirs: BTreeMap<String, String> = packages
        .iter()
        .filter_map(|p| p.name.clone().map(|n| (n, p.dir.clone())))
        .collect();

    let mut used: Vec<HashSet<String>> = vec![HashSet::new(); packages.len()];

    // 1. Imports, from every analysed file, alive or not. Counting dead files
    //    as users keeps this check conservative.
    for f in &g.files {
        for spec in &f.facts.specifiers {
            match f.target(spec) {
                Some(Target::Package { name, .. }) => {
                    used[f.pkg].insert(name.clone());
                }
                // A bare specifier that resolved to a workspace's source still uses
                // that workspace's package (`"@ws/core": "*"` is used by `import '@ws/core'`).
                Some(Target::File(_)) if is_bare(spec) => {
                    used[f.pkg].insert(package_name(spec));
                }
                _ => {}
            }
        }
        for d in &f.facts.dynamic {
            if let crate::facts::DynSpec::Static(s) = &d.spec
                && let Some(Target::Package { name, .. }) = f.target(s)
            {
                used[f.pkg].insert(name.clone());
            }
        }
    }

    // 2. Scripts, config files, nest implicit packages, and ignoreDependencies.
    let mut unknown_bins = vec![false; packages.len()];
    for (pi, p) in packages.iter().enumerate() {
        let declared: HashSet<String> = p.declared_deps().into_iter().map(|(n, _)| n).collect();
        for script in p.scripts() {
            for bin in script_bins(&script) {
                if declared.contains(&bin) {
                    used[pi].insert(bin.clone());
                }
                if has_node_modules {
                    if let Some(pkg) = installed_bin_owner(root, &bin, &declared) {
                        used[pi].insert(pkg);
                    }
                } else if let Some((_, pkg)) = KNOWN_BINS.iter().find(|(b, _)| *b == bin) {
                    used[pi].insert(pkg.to_string());
                } else if !declared.contains(&bin) {
                    unknown_bins[pi] = true;
                }
            }
        }
        for name in &cfg.file.ignore_dependencies {
            used[pi].insert(name.clone());
        }
        if nest_active {
            for name in NEST_IMPLICIT {
                used[pi].insert(name.to_string());
            }
        }
    }
    // Config files live next to each package.json. They are not source files, so
    // the graph does not contain them: read each package folder directly.
    for (pi, p) in packages.iter().enumerate() {
        let Ok(entries) = std::fs::read_dir(root.join(&p.dir)) else {
            continue;
        };
        let mut configs: Vec<String> = entries
            .flatten()
            .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| is_config_file(n))
            .collect();
        configs.sort();
        for name_file in configs {
            let Ok(text) = std::fs::read_to_string(root.join(&p.dir).join(&name_file)) else {
                continue;
            };
            for (name, _) in packages[pi].declared_deps() {
                let quoted = [
                    format!("'{name}'"),
                    format!("\"{name}\""),
                    format!("'{name}/"),
                    format!("\"{name}/"),
                ];
                if quoted.iter().any(|q| text.contains(q.as_str())) {
                    used[pi].insert(name);
                }
            }
        }
    }

    let mut issues = Vec::new();

    // 3. unused-dependency.
    for (pi, p) in packages.iter().enumerate() {
        let Some(manifest) = &p.manifest_rel else {
            continue;
        };
        for (name, section) in p.declared_deps() {
            if section == "peerDependencies" {
                continue; // SPEC: peers of a used package are never reported.
            }
            let used_here = if let Some(base) = name.strip_prefix("@types/") {
                let real = base.replace("__", "/");
                let real = if base.contains("__") {
                    format!("@{real}")
                } else {
                    real
                };
                used[pi].contains(&real) || used[pi].contains(&name)
            } else {
                used[pi].contains(&name)
            };
            if used_here {
                continue;
            }
            let Some(sev) = cfg.severity(Code::UnusedDependency, Some(p.dir.as_str()), &ws_dirs)
            else {
                continue;
            };
            let mut issue = Issue::new(
                Code::UnusedDependency,
                manifest,
                format!("listed in {section} but never imported or run by a script"),
            );
            issue.severity = sev;
            issue.symbol = Some(name.clone());
            let (line, col) = p.locate_key(&name);
            issue.line = line;
            issue.col = col;
            issue.end_line = line;
            if !has_node_modules {
                issue.confidence = Confidence::Medium;
                issue.tag = Some("no-node-modules");
                issue
                    .reason
                    .push_str(" (node_modules not installed, so binary names were not checked)");
            }
            issues.push(issue);
        }
        if unknown_bins[pi] && !has_node_modules {
            warnings.push(format!(
                "{}: install dependencies to check script binaries",
                if p.dir.is_empty() { "root" } else { &p.dir }
            ));
        }
    }

    // 4. unlisted-dependency: imported but not declared by the nearest package
    //    or the root package.
    let root_declared: HashSet<String> = packages
        .iter()
        .find(|p| p.dir.is_empty())
        .map(|p| p.declared_deps().into_iter().map(|(n, _)| n).collect())
        .unwrap_or_default();
    for f in &g.files {
        if f.ignored {
            continue;
        }
        let p = &packages[f.pkg];
        let declared: HashSet<String> = p.declared_deps().into_iter().map(|(n, _)| n).collect();
        for spec in &f.facts.specifiers {
            // A bare import is a package use, whether it resolved to an installed
            // package or to a workspace's source.
            let name = match f.target(spec) {
                Some(Target::Package { name, .. }) => name.clone(),
                Some(Target::File(_))
                    if is_bare(spec) && workspace_names.contains(&package_name(spec)) =>
                {
                    package_name(spec)
                }
                _ => continue,
            };
            let name = &name;
            if declared.contains(name)
                || root_declared.contains(name)
                || workspace_names.contains(name)
            {
                continue;
            }
            if name.starts_with("@types/") || p.name.as_deref() == Some(name.as_str()) {
                continue;
            }
            if cfg.file.ignore_dependencies.contains(name) {
                continue;
            }
            let Some(sev) = cfg.severity(Code::UnlistedDependency, Some(p.dir.as_str()), &ws_dirs)
            else {
                continue;
            };
            let mut issue = Issue::new(
                Code::UnlistedDependency,
                &f.rel,
                format!("imported but not listed in {}", manifest_name(p)),
            );
            issue.severity = sev;
            issue.symbol = Some(name.clone());
            let (line, col) = import_pos(f, spec);
            issue.line = line;
            issue.col = col;
            issue.end_line = line;
            issues.push(issue);
        }
    }
    let _ = alive_prod;
    DepOutput { issues, warnings }
}

fn manifest_name(p: &Package) -> String {
    p.manifest_rel
        .clone()
        .unwrap_or_else(|| "package.json".into())
}

fn import_pos(f: &crate::graph::FileNode, spec: &str) -> (u32, u32) {
    if let Some(i) = f.facts.imports.iter().find(|i| i.from == spec) {
        return (i.line, i.col);
    }
    if let Some(d) = f
        .facts
        .dynamic
        .iter()
        .find(|d| matches!(&d.spec, crate::facts::DynSpec::Static(s) if s == spec))
    {
        return (d.line, d.col);
    }
    (1, 1)
}

/// For a bin name, the package that owns it in node_modules/.bin, if installed.
fn installed_bin_owner(root: &Path, bin: &str, declared: &HashSet<String>) -> Option<String> {
    for dep in declared {
        let manifest = root.join("node_modules").join(dep).join("package.json");
        let Ok(text) = std::fs::read_to_string(&manifest) else {
            continue;
        };
        let Ok(v) = crate::jsonc::parse(&text) else {
            continue;
        };
        match v.get("bin") {
            Some(serde_json::Value::Object(o)) if o.contains_key(bin) => return Some(dep.clone()),
            Some(serde_json::Value::String(_)) if dep == bin => return Some(dep.clone()),
            _ => {}
        }
    }
    None
}
