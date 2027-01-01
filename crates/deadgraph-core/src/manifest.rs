//! Reads package.json files and discovers workspace packages for npm,
//! Yarn, Bun (package.json `workspaces`) and pnpm (`pnpm-workspace.yaml`).

use crate::error::Error;
use crate::jsonc;
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Package {
    /// Project-relative directory with `/` separators. `""` is the root.
    pub dir: String,
    /// Project-relative path of package.json, or None when the package has none.
    pub manifest_rel: Option<String>,
    pub name: Option<String>,
    pub text: String,
    pub json: Value,
    /// `outDir` and `rootDir` from the package's tsconfig.json, relative to the package dir.
    pub out_dir: Option<String>,
    pub root_dir: Option<String>,
    /// tsconfig `paths` keys (aliases), with the `*` wildcard kept.
    pub path_aliases: Vec<String>,
}

impl Package {
    pub fn is_private(&self) -> bool {
        self.json.get("private").and_then(Value::as_bool) == Some(true)
    }

    /// Dependency names from all sections, with their section name.
    pub fn declared_deps(&self) -> Vec<(String, &'static str)> {
        let mut out = Vec::new();
        for (key, label) in [
            ("dependencies", "dependencies"),
            ("devDependencies", "devDependencies"),
            ("peerDependencies", "peerDependencies"),
            ("optionalDependencies", "optionalDependencies"),
        ] {
            if let Some(obj) = self.json.get(key).and_then(Value::as_object) {
                for name in obj.keys() {
                    out.push((name.clone(), label));
                }
            }
        }
        out
    }

    pub fn scripts(&self) -> Vec<String> {
        self.json
            .get("scripts")
            .and_then(Value::as_object)
            .map(|o| {
                o.values()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Project-relative path of `rel` within this package's directory.
    pub fn join(&self, rel: &str) -> String {
        let rel = rel.trim_start_matches("./");
        if self.dir.is_empty() {
            rel.to_string()
        } else {
            format!("{}/{rel}", self.dir)
        }
    }

    /// Line and column (1-based) of the first `"key"` occurrence in the manifest text.
    pub fn locate_key(&self, key: &str) -> (u32, u32) {
        let needle = format!("\"{key}\"");
        for (i, line) in self.text.lines().enumerate() {
            if let Some(col) = line.find(&needle) {
                return ((i + 1) as u32, (col + 1) as u32);
            }
        }
        (1, 1)
    }
}

fn read_json(path: &Path) -> Result<Option<(String, Value)>, Error> {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            let v = jsonc::parse(&text)
                .map_err(|e| Error::Config(format!("{}: {e}", path.display())))?;
            Ok(Some((text, v)))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::Config(format!("{}: {e}", path.display()))),
    }
}

/// Reads outDir, rootDir and path aliases from a package's tsconfig.json,
/// following relative `extends` chains. outDir and rootDir are taken as written,
/// relative to the package dir, even when set in a base config (an assumption, see DECISIONS.md). A child's `paths` replaces the base's
/// `paths` as a whole, the way TypeScript reads them. Package-name extends
/// (`"extends": "@tsconfig/node20/..."`) need node_modules and are not followed.
fn tsconfig_info(dir: &Path) -> (Option<String>, Option<String>, Vec<String>) {
    let mut out_dir = None;
    let mut root_dir = None;
    let mut aliases: Option<Vec<String>> = None;
    let mut cur = dir.join("tsconfig.json");
    let mut base_dir = dir.to_path_buf();
    // Walk from the child outwards: the first value found wins for each key.
    for _ in 0..16 {
        let Ok(Some((_, v))) = read_json(&cur) else {
            break;
        };
        let co = v.get("compilerOptions");
        let get = |k: &str| {
            co.and_then(|c| c.get(k))
                .and_then(Value::as_str)
                .map(|s| s.trim_start_matches("./").trim_end_matches('/').to_string())
        };
        if out_dir.is_none() {
            out_dir = get("outDir");
        }
        if root_dir.is_none() {
            root_dir = get("rootDir");
        }
        if aliases.is_none()
            && let Some(p) = co.and_then(|c| c.get("paths")).and_then(Value::as_object)
        {
            aliases = Some(p.keys().cloned().collect());
        }
        match v.get("extends").and_then(Value::as_str) {
            Some(e) if e.starts_with('.') => {
                let next = base_dir.join(e);
                base_dir = next
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| base_dir.clone());
                cur = next;
            }
            _ => break,
        }
    }
    (out_dir, root_dir, aliases.unwrap_or_default())
}

/// Reads the root package and every workspace package. Workspaces come from
/// `workspaces` in the root package.json (npm, Yarn, Bun), or from
/// `pnpm-workspace.yaml` (pnpm). Globs support a trailing `/*` and `/**`.
pub fn discover(root: &Path) -> Result<Vec<Package>, Error> {
    let mut dirs: Vec<String> = vec![String::new()];
    let root_json = read_json(&root.join("package.json"))?;
    let mut patterns: Vec<String> = Vec::new();
    if let Some((_, v)) = &root_json {
        match v.get("workspaces") {
            Some(Value::Array(a)) => {
                patterns.extend(a.iter().filter_map(Value::as_str).map(String::from))
            }
            Some(Value::Object(o)) => {
                if let Some(Value::Array(a)) = o.get("packages") {
                    patterns.extend(a.iter().filter_map(Value::as_str).map(String::from));
                }
            }
            _ => {}
        }
    }
    if let Ok(text) = std::fs::read_to_string(root.join("pnpm-workspace.yaml")) {
        patterns.extend(parse_pnpm_packages(&text));
    }
    for pat in &patterns {
        if let Some(neg) = pat.strip_prefix('!') {
            let neg = neg
                .trim_start_matches("./")
                .trim_end_matches('/')
                .to_string();
            dirs.retain(|d| d != &neg);
            continue;
        }
        for d in expand(root, pat) {
            if !dirs.contains(&d) {
                dirs.push(d);
            }
        }
    }
    dirs.sort();
    dirs.dedup();

    let mut packages = Vec::new();
    for dir in dirs {
        let abs = if dir.is_empty() {
            root.to_path_buf()
        } else {
            root.join(&dir)
        };
        let manifest = read_json(&abs.join("package.json"))?;
        let (out_dir, root_dir, path_aliases) = tsconfig_info(&abs);
        let manifest_rel = manifest.as_ref().map(|_| {
            if dir.is_empty() {
                "package.json".to_string()
            } else {
                format!("{dir}/package.json")
            }
        });
        let (text, json) = match manifest {
            Some(m) => m,
            None if dir.is_empty() => (String::new(), Value::Object(Default::default())),
            None => continue,
        };
        let name = json.get("name").and_then(Value::as_str).map(String::from);
        packages.push(Package {
            dir,
            manifest_rel,
            name,
            text,
            json,
            out_dir,
            root_dir,
            path_aliases,
        });
    }
    Ok(packages)
}

fn expand(root: &Path, pattern: &str) -> Vec<String> {
    let pattern = pattern.trim_start_matches("./").trim_end_matches('/');
    let mut out = Vec::new();
    if let Some(base) = pattern.strip_suffix("/**") {
        walk_dirs(root, base, true, &mut out);
    } else if let Some(base) = pattern.strip_suffix("/*") {
        walk_dirs(root, base, false, &mut out);
    } else if !pattern.contains('*') {
        out.push(pattern.to_string());
    }
    out.sort();
    out
}

fn walk_dirs(root: &Path, base: &str, recursive: bool, out: &mut Vec<String>) {
    let Ok(rd) = std::fs::read_dir(root.join(base)) else {
        return;
    };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let name = e.file_name().to_string_lossy().to_string();
        if name == "node_modules" || name.starts_with('.') || !e.path().is_dir() {
            continue;
        }
        let rel = if base.is_empty() {
            name
        } else {
            format!("{base}/{name}")
        };
        if root.join(&rel).join("package.json").is_file() {
            out.push(rel.clone());
        }
        if recursive {
            walk_dirs(root, &rel, true, out);
        }
    }
}

/// Minimal reader for the `packages:` list in pnpm-workspace.yaml.
pub fn parse_pnpm_packages(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_list = false;
    for line in text.lines() {
        let t = line.trim_end();
        if t.starts_with("packages:") {
            in_list = true;
            continue;
        }
        if in_list {
            if let Some(item) = t.trim_start().strip_prefix("- ") {
                out.push(
                    item.trim()
                        .trim_matches(|c| c == '\'' || c == '"')
                        .to_string(),
                );
            } else if !t.trim().is_empty() && !t.starts_with(' ') && !t.starts_with('\t') {
                in_list = false;
            }
        }
    }
    out
}

/// The package that owns a project-relative path: the one with the longest matching dir.
pub fn owner(packages: &[Package], rel: &str) -> usize {
    let mut best = 0;
    let mut best_len: isize = -1;
    for (i, p) in packages.iter().enumerate() {
        let inside = p.dir.is_empty() || rel == p.dir || rel.starts_with(&format!("{}/", p.dir));
        if inside && p.dir.len() as isize > best_len {
            best = i;
            best_len = p.dir.len() as isize;
        }
    }
    best
}

pub fn abs_of(root: &Path, rel: &str) -> PathBuf {
    root.join(rel)
}
