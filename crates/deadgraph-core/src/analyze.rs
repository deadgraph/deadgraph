//! The pipeline from SPEC section 5, in order:
//! config, discovery, parse, resolve, graph, mark-and-sweep, issues.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use rayon::prelude::*;

use crate::adapter::parse::parse_file;
use crate::adapter::resolve::{Resolve, Resolved, is_bare, package_name};
use crate::config::{Config, NestMode};
use crate::discover;
use crate::error::Error;
use crate::facts::{DynSpec, ExportKind, FileFacts};
use crate::graph::{FileNode, Graph, Target};
use crate::issue::{Code, Confidence, Issue};
use crate::manifest::{self, Package};
use crate::{deps, nest, orm, symbols};

#[derive(Debug, Clone, Default)]
pub struct Options {
    pub root: PathBuf,
    /// Explicit config path. When None, `<root>/deadgraph.json` is read if present.
    pub config: Option<PathBuf>,
    /// Overrides the config's `production` setting.
    pub production: Option<bool>,
    /// Worker threads for parsing. None uses rayon's default.
    pub threads: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    pub file: Option<String>,
    pub message: String,
}

/// A workspace package, for `--workspace`. The root package is not one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workspace {
    pub name: Option<String>,
    /// Project-relative folder with `/` separators.
    pub dir: String,
}

/// Wall-clock time of one step of `analyze`, for `--timings`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub name: &'static str,
    pub elapsed: std::time::Duration,
}

/// Records the time between steps.
struct Clock {
    last: std::time::Instant,
    steps: Vec<Step>,
}

impl Clock {
    fn start() -> Self {
        Clock {
            last: std::time::Instant::now(),
            steps: Vec::new(),
        }
    }

    /// Ends the step that just finished, and names it.
    fn lap(&mut self, name: &'static str) {
        let now = std::time::Instant::now();
        self.steps.push(Step {
            name,
            elapsed: now.duration_since(self.last),
        });
        self.last = now;
    }
}

#[derive(Debug)]
pub struct Analysis {
    /// Every issue with severity set, before the confidence filter.
    pub issues: Vec<Issue>,
    pub warnings: Vec<Warning>,
    pub files: usize,
    pub production_entries: Vec<String>,
    pub test_entries: Vec<String>,
    pub graph: Graph,
    pub alive_prod: Vec<bool>,
    pub alive_all: Vec<bool>,
    /// BFS parents from all entries, for `why`.
    pub parent: Vec<Option<usize>>,
    /// Export usage from production entries only, and from all entries.
    pub usage_prod: symbols::Usage,
    pub usage_all: symbols::Usage,
    pub min_confidence: Confidence,
    pub production: bool,
    pub nest_active: bool,
    /// Packages below the root, in the order discovered.
    pub workspaces: Vec<Workspace>,
    /// Time of each step, in order.
    pub timings: Vec<Step>,
}

impl Analysis {
    /// Resolves `--workspace`: a package name, or a folder such as `packages/app`.
    /// Returns the folder. The error lists the workspaces that exist.
    pub fn workspace_dir(&self, selector: &str) -> Result<String, Error> {
        let folder = selector.trim_start_matches("./").trim_end_matches('/');
        if let Some(ws) = self
            .workspaces
            .iter()
            .find(|w| w.name.as_deref() == Some(selector) || w.dir == folder)
        {
            return Ok(ws.dir.clone());
        }
        let names: Vec<String> = self
            .workspaces
            .iter()
            .map(|w| w.name.clone().unwrap_or_else(|| w.dir.clone()))
            .collect();
        Err(Error::Usage(if names.is_empty() {
            "--workspace: this project has no workspaces".to_string()
        } else {
            format!(
                "--workspace: no workspace named {selector:?}. Workspaces: {}",
                names.join(", ")
            )
        }))
    }

    pub fn index_of(&self, rel: &str) -> Option<usize> {
        self.graph.index.get(rel).copied()
    }
}

const CONVENTIONAL_ENTRIES: [&str; 5] = ["src/main", "src/index", "src/server", "src/app", "index"];

const CONFIG_ENTRY_PATTERN: &str = r"^(eslint\.config|vite\.config|vitest\.config|jest\.config|prettier\.config|playwright\.config|webpack\.config|rollup\.config|next\.config|nuxt\.config|tailwind\.config|postcss\.config|babel\.config|drizzle\.config|astro\.config|svelte\.config|\.eslintrc|\.prettierrc)(\..+)?$|^knexfile(\..+)?$";

pub fn is_test_path(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    if name.contains(".test.") || name.contains(".spec.") || name.contains("-spec.") {
        return true;
    }
    rel.split('/')
        .take(rel.split('/').count().saturating_sub(1))
        .any(|d| matches!(d, "__tests__" | "test" | "tests"))
}

fn is_dts(rel: &str) -> bool {
    rel.ends_with(".d.ts") || rel.ends_with(".d.mts") || rel.ends_with(".d.cts")
}

fn normalize(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

fn dir_of(rel: &str) -> &str {
    rel.rsplit_once('/').map(|(d, _)| d).unwrap_or("")
}

/// Maps a build output path back to its source file (SPEC section 9).
fn map_output(pkg: &Package, rel_in_pkg: &str, files: &BTreeSet<String>) -> Option<String> {
    let rel_in_pkg = rel_in_pkg.trim_start_matches("./");
    let candidates_for = |base: &str| -> Vec<String> {
        let stem = base
            .strip_suffix(".d.ts")
            .or_else(|| base.strip_suffix(".js"))
            .or_else(|| base.strip_suffix(".mjs"))
            .or_else(|| base.strip_suffix(".cjs"))
            .or_else(|| base.strip_suffix(".jsx"))
            .or_else(|| base.strip_suffix(".ts"))
            .or_else(|| base.strip_suffix(".tsx"))
            .unwrap_or(base);
        let mut v = vec![base.to_string()];
        for ext in [".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"] {
            v.push(format!("{stem}{ext}"));
        }
        v.push(format!("{stem}/index.ts"));
        v
    };
    let join = |rel: &str| pkg.join(rel);
    if let Some(out) = &pkg.out_dir {
        let prefix = format!("{out}/");
        if let Some(rest) = rel_in_pkg.strip_prefix(&prefix) {
            let src_root = pkg.root_dir.clone().unwrap_or_default();
            let mapped = if src_root.is_empty() {
                rest.to_string()
            } else {
                format!("{src_root}/{rest}")
            };
            for c in candidates_for(&mapped) {
                let p = join(&c);
                if files.contains(&p) {
                    return Some(p);
                }
            }
        }
    }
    // No outDir: a dist-like path is mapped to src/ as a fallback.
    for dist in ["dist/", "build/", "lib/", "out/"] {
        if let Some(rest) = rel_in_pkg.strip_prefix(dist) {
            for c in candidates_for(&format!("src/{rest}")) {
                let p = join(&c);
                if files.contains(&p) {
                    return Some(p);
                }
            }
        }
    }
    for c in candidates_for(rel_in_pkg) {
        let p = join(&c);
        if files.contains(&p) {
            return Some(p);
        }
    }
    None
}

/// Entries from package.json fields, scripts and conventions.
fn package_entries(pkg: &Package, files: &BTreeSet<String>) -> Vec<String> {
    let mut raw: Vec<String> = Vec::new();
    for key in ["main", "module", "types", "typings"] {
        if let Some(s) = pkg.json.get(key).and_then(|v| v.as_str()) {
            raw.push(s.to_string());
        }
    }
    match pkg.json.get("bin") {
        Some(serde_json::Value::String(s)) => raw.push(s.clone()),
        Some(serde_json::Value::Object(o)) => {
            raw.extend(o.values().filter_map(|v| v.as_str()).map(String::from))
        }
        _ => {}
    }
    if let Some(exports) = pkg.json.get("exports") {
        collect_export_strings(exports, &mut raw);
    }
    for script in pkg.scripts() {
        for tok in script.split_whitespace() {
            let tok = tok.trim_matches(|c| c == '"' || c == '\'');
            // A path with no extension is still a file to run: `node dist/main` runs
            // dist/main.js. `map_output` checks that a file exists, so a token that names
            // nothing adds nothing.
            if tok.contains('/') && !tok.starts_with('-') {
                raw.push(tok.to_string());
            }
        }
    }
    let mut out = BTreeSet::new();
    for r in raw {
        if r.contains('*') {
            // A wildcard export (`./feature/*` -> `./src/features/*.ts`) exposes every matching file.
            let pattern = pkg.join(r.trim_start_matches("./"));
            if let Ok(g) = globset::Glob::new(&pattern) {
                let m = g.compile_matcher();
                for f in files.iter().filter(|f| m.is_match(f.as_str())) {
                    out.insert(f.clone());
                }
            }
            continue;
        }
        // The file the manifest names is an entry in its own right: it is what a
        // consumer loads, even when a source file mirrors it (`dist/x.mjs` and `src/x.ts`).
        let literal = pkg.join(r.trim_start_matches("./"));
        if files.contains(&literal) {
            out.insert(literal);
        }
        if let Some(p) = map_output(pkg, &r, files) {
            out.insert(p);
        }
    }
    for conv in CONVENTIONAL_ENTRIES {
        if let Some(p) = map_output(pkg, conv, files) {
            out.insert(p);
        }
    }
    let re = regex_lite(CONFIG_ENTRY_PATTERN);
    for f in files {
        if dir_of(f) == pkg.dir.as_str() || (pkg.dir.is_empty() && !f.contains('/')) {
            let name = f.rsplit('/').next().unwrap_or(f);
            if re(name) {
                out.insert(f.clone());
            }
        }
    }
    out.into_iter().collect()
}

fn collect_export_strings(v: &serde_json::Value, out: &mut Vec<String>) {
    match v {
        serde_json::Value::String(s) => out.push(s.clone()),
        serde_json::Value::Array(a) => a.iter().for_each(|x| collect_export_strings(x, out)),
        serde_json::Value::Object(o) => o.values().for_each(|x| collect_export_strings(x, out)),
        _ => {}
    }
}

/// Minimal matcher for the one fixed pattern used above (avoids a regex dependency).
fn regex_lite(_pattern: &str) -> impl Fn(&str) -> bool {
    |name: &str| {
        let bases = [
            "eslint.config",
            "vite.config",
            "vitest.config",
            "jest.config",
            "prettier.config",
            "playwright.config",
            "webpack.config",
            "rollup.config",
            "next.config",
            "nuxt.config",
            "tailwind.config",
            "postcss.config",
            "babel.config",
            "drizzle.config",
            "astro.config",
            "svelte.config",
            ".eslintrc",
            ".prettierrc",
            "knexfile",
        ];
        bases
            .iter()
            .any(|b| name == *b || name.starts_with(&format!("{b}.")))
    }
}

/// Resolves a bare specifier that names a workspace package to its source file.
fn workspace_source(
    packages: &[Package],
    name: &str,
    subpath: &str,
    files: &BTreeSet<String>,
) -> Option<String> {
    let pkg = packages.iter().find(|p| p.name.as_deref() == Some(name))?;
    let mut candidates: Vec<String> = Vec::new();
    match pkg.json.get("exports") {
        Some(exports) => {
            let key = if subpath.is_empty() {
                ".".to_string()
            } else {
                format!("./{subpath}")
            };
            let target = match exports {
                serde_json::Value::Object(o) if o.keys().any(|k| k.starts_with('.')) => {
                    o.get(&key).cloned()
                }
                other if subpath.is_empty() => Some(other.clone()),
                _ => None,
            };
            if let Some(t) = target {
                let mut strings = Vec::new();
                collect_export_strings(&t, &mut strings);
                candidates.extend(strings);
            }
        }
        None => {
            if subpath.is_empty() {
                for k in ["types", "typings", "module", "main"] {
                    if let Some(s) = pkg.json.get(k).and_then(|v| v.as_str()) {
                        candidates.push(s.to_string());
                    }
                }
            } else {
                candidates.push(subpath.to_string());
            }
        }
    }
    for c in candidates {
        if let Some(p) = map_output(pkg, &c, files) {
            return Some(p);
        }
    }
    None
}

fn alias_matches(aliases: &[String], spec: &str) -> bool {
    aliases.iter().any(|a| {
        if let Some(prefix) = a.strip_suffix('*') {
            spec.starts_with(prefix)
        } else {
            a == spec
        }
    })
}

/// Everything a specifier needs to be resolved. Bundled so call sites stay short.
struct ResolveCtx<'a> {
    resolver: &'a Resolve,
    root: &'a Path,
    packages: &'a [Package],
    files: &'a BTreeSet<String>,
    index: &'a HashMap<String, usize>,
}

fn resolve_spec(ctx: &ResolveCtx, pkg: &Package, from_rel: &str, spec: &str) -> Target {
    let (resolver, root, packages, files, index) =
        (ctx.resolver, ctx.root, ctx.packages, ctx.files, ctx.index);
    let from_abs = root.join(from_rel);
    match resolver.resolve(&from_abs, spec) {
        Resolved::Builtin => Target::Builtin,
        Resolved::File(p) => {
            let rel = p
                .strip_prefix(root)
                .map(|r| r.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            match index.get(&rel) {
                Some(i) => Target::File(*i),
                None if files.contains(&rel) => Target::Unresolved,
                None => Target::Asset,
            }
        }
        Resolved::Unresolved => Target::Unresolved,
        Resolved::Package { name, installed } => {
            if is_bare(spec) && alias_matches(&pkg.path_aliases, spec) {
                return Target::Unresolved;
            }
            if packages
                .iter()
                .any(|p| p.name.as_deref() == Some(name.as_str()))
            {
                let sub = spec
                    .strip_prefix(name.as_str())
                    .unwrap_or("")
                    .trim_start_matches('/');
                if let Some(src) = workspace_source(packages, &name, sub, files)
                    && let Some(i) = index.get(&src)
                {
                    return Target::File(*i);
                }
            }
            let _ = package_name(spec);
            Target::Package { name, installed }
        }
    }
}

/// Runs the whole analysis. Pure with respect to output: never prints.
pub fn analyze(opts: &Options) -> Result<Analysis, Error> {
    let root = std::fs::canonicalize(&opts.root)
        .map_err(|e| Error::Usage(format!("{}: {e}", opts.root.display())))?;
    if !root.is_dir() {
        return Err(Error::Usage(format!(
            "{} is not a directory",
            root.display()
        )));
    }

    let mut clock = Clock::start();

    // 1. Config.
    let (cfg_path, explicit) = match &opts.config {
        Some(p) => (p.clone(), true),
        None => (root.join("deadgraph.json"), false),
    };
    let mut config = Config::load(&cfg_path, explicit)?;
    if let Some(p) = opts.production {
        config.file.production = p;
    }
    let production = config.file.production;

    clock.lap("config");

    // 2. Packages and discovery.
    let packages = manifest::discover(&root)?;
    let output_dirs: BTreeSet<String> = packages
        .iter()
        .filter_map(|p| p.out_dir.as_ref().map(|o| p.join(o)))
        .collect();
    let scanned = discover::scan(&root, &output_dirs);
    let project_filter = if config.file.project.is_empty() {
        None
    } else {
        Some(discover::build_globs(&config.file.project).map_err(Error::Config)?)
    };
    let ignore = discover::build_globs(&config.file.ignore).map_err(Error::Config)?;
    let files: Vec<String> = scanned
        .into_iter()
        .filter(|f| {
            project_filter
                .as_ref()
                .map(|g| g.is_match(f))
                .unwrap_or(true)
        })
        .collect();
    let file_set: BTreeSet<String> = files.iter().cloned().collect();

    clock.lap("discovery");

    // 3. Parse in parallel. Each file's arena is freed inside parse_file.
    let parse_all = || -> Vec<FileFacts> {
        files
            .par_iter()
            .map(|rel| parse_file(rel, &root.join(rel)))
            .collect()
    };
    let facts: Vec<FileFacts> = match opts.threads {
        Some(n) => rayon::ThreadPoolBuilder::new()
            .num_threads(n.max(1))
            .build()
            .map_err(|e| Error::Internal(e.to_string()))?
            .install(parse_all),
        None => parse_all(),
    };

    clock.lap("parse");

    // 4. File nodes.
    let mut warnings: Vec<Warning> = Vec::new();

    // Ignore entries that match nothing are probably stale. Say so, so that they get fixed.
    for pat in &config.file.ignore {
        let one = discover::build_globs(std::slice::from_ref(pat)).map_err(Error::Config)?;
        if !files.iter().any(|f| one.is_match(f)) {
            warnings.push(Warning {
                file: None,
                message: format!("ignore pattern {pat:?} matches no file"),
            });
        }
    }
    for glob in config.file.ignore_exports.keys() {
        let one = discover::build_globs(std::slice::from_ref(glob)).map_err(Error::Config)?;
        if !files.iter().any(|f| one.is_match(f)) {
            warnings.push(Warning {
                file: None,
                message: format!("ignoreExports pattern {glob:?} matches no file"),
            });
        }
    }
    for name in &config.file.ignore_dependencies {
        let declared = packages.iter().any(|p| {
            [
                "dependencies",
                "devDependencies",
                "peerDependencies",
                "optionalDependencies",
            ]
            .iter()
            .any(|k| p.json.get(*k).and_then(|v| v.get(name.as_str())).is_some())
        });
        if !declared {
            warnings.push(Warning {
                file: None,
                message: format!(
                    "ignoreDependencies entry {name:?} is not a dependency of any package"
                ),
            });
        }
    }

    let mut nodes: Vec<FileNode> = Vec::with_capacity(files.len());
    for (rel, f) in files.iter().zip(facts) {
        if let Some(err) = &f.read_error {
            warnings.push(Warning {
                file: Some(rel.clone()),
                message: format!("cannot read file: {err}"),
            });
        } else if f.parse_errors > 0 {
            warnings.push(Warning {
                file: Some(rel.clone()),
                message: format!(
                    "{} syntax error(s); facts are partial, exports in this file are not reported",
                    f.parse_errors
                ),
            });
        }
        nodes.push(FileNode {
            rel: rel.clone(),
            pkg: manifest::owner(&packages, rel),
            is_test: is_test_path(rel),
            is_dts: is_dts(rel),
            ignored: ignore.is_match(rel),
            facts: f,
            resolved: HashMap::new(),
            dyn_targets: vec![],
            dyn_unknown: false,
            entry_prod: false,
            entry_test: false,
        });
    }
    let index: HashMap<String, usize> = nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.rel.clone(), i))
        .collect();

    clock.lap("file nodes");

    // 5. Resolve every static specifier (and static dynamic imports) in parallel.
    let resolver = Resolve::new(&root);
    let ctx = ResolveCtx {
        resolver: &resolver,
        root: &root,
        packages: &packages,
        files: &file_set,
        index: &index,
    };
    let resolved: Vec<HashMap<String, Target>> = nodes
        .par_iter()
        .map(|n| {
            let pkg = &packages[n.pkg];
            let mut specs: BTreeSet<String> = n.facts.specifiers.iter().cloned().collect();
            for d in &n.facts.dynamic {
                if let DynSpec::Static(s) = &d.spec {
                    specs.insert(s.clone());
                }
            }
            specs
                .into_iter()
                .map(|s| {
                    let t = resolve_spec(&ctx, pkg, &n.rel, &s);
                    (s, t)
                })
                .collect()
        })
        .collect();
    for (n, map) in nodes.iter_mut().zip(resolved) {
        n.resolved = map;
    }

    clock.lap("resolve");

    // 6. Dynamic imports with a fixed prefix: every matching file is alive.
    for i in 0..nodes.len() {
        let dir = dir_of(&nodes[i].rel).to_string();
        let mut targets = Vec::new();
        let mut unknown = false;
        for d in nodes[i].facts.dynamic.clone() {
            match d.spec {
                DynSpec::Static(_) => {}
                DynSpec::Unknown => unknown = true,
                DynSpec::Prefix { prefix, suffix } => {
                    let base = normalize(&format!("{dir}/{prefix}"));
                    let want_dir = prefix.ends_with('/');
                    let suffix_stem = suffix
                        .rsplit_once('.')
                        .map(|(s, _)| s.to_string())
                        .unwrap_or_else(|| suffix.clone());
                    for (j, cand) in nodes.iter().enumerate() {
                        let ok = if want_dir {
                            cand.rel.starts_with(&format!("{base}/")) || cand.rel == base
                        } else {
                            cand.rel.starts_with(&base)
                        };
                        let ok = ok
                            && (suffix.is_empty()
                                || cand.rel.ends_with(&suffix)
                                || strip_ext(&cand.rel).ends_with(&suffix_stem));
                        if ok {
                            targets.push(j);
                        }
                    }
                }
            }
        }
        targets.sort_unstable();
        targets.dedup();
        nodes[i].dyn_targets = targets;
        nodes[i].dyn_unknown = unknown;
    }
    let dyn_unknown_dirs: BTreeSet<String> = nodes
        .iter()
        .filter(|n| n.dyn_unknown)
        .map(|n| dir_of(&n.rel).to_string())
        .collect();
    for n in &nodes {
        if n.dyn_unknown {
            warnings.push(Warning {
                file: Some(n.rel.clone()),
                message: "dynamic import with a name that cannot be resolved statically; files in this directory get lower confidence".into(),
            });
        }
    }

    clock.lap("dynamic imports");

    // 7. Entries.
    let mut prod_entries: BTreeSet<String> = BTreeSet::new();
    let mut test_entries: BTreeSet<String> = BTreeSet::new();
    if config.file.auto_entries {
        for pkg in &packages {
            prod_entries.extend(package_entries(pkg, &file_set));
        }
        if nest::detect(&packages) {
            prod_entries.extend(nest::entries(&root, &file_set));
        }
        // Files that an ORM setup names with a fixed glob are loaded, so they are entries.
        let orm_globs: Vec<String> = nodes
            .iter()
            .flat_map(|n| n.facts.orm_configs.iter().flat_map(orm::fixed_globs))
            .collect();
        if !orm_globs.is_empty() {
            let globs = discover::build_globs(&orm_globs).map_err(Error::Config)?;
            for f in &file_set {
                if globs.is_match(f) {
                    prod_entries.insert(f.clone());
                }
            }
        }
    }
    if !config.file.entry.is_empty() {
        let globs = discover::build_globs(&config.file.entry).map_err(Error::Config)?;
        for f in &file_set {
            if globs.is_match(f) {
                prod_entries.insert(f.clone());
            }
        }
    }
    for f in &file_set {
        if is_test_path(f) {
            test_entries.insert(f.clone());
        }
    }
    // A test file is not a production entry, even if a convention names it.
    prod_entries.retain(|f| !is_test_path(f));
    if prod_entries.is_empty() {
        return Err(Error::NoEntries(
            "no production entry found. Add \"entry\" to deadgraph.json, or set \"main\" or \"bin\" in package.json. Nothing was reported, because with no entries every file would look dead.".into(),
        ));
    }

    let production_entries: Vec<String> = prod_entries.iter().cloned().collect();
    let test_entry_list: Vec<String> = if production {
        vec![]
    } else {
        test_entries.iter().cloned().collect()
    };
    for f in &production_entries {
        if let Some(&i) = index.get(f) {
            nodes[i].entry_prod = true;
        }
    }
    for f in &test_entry_list {
        if let Some(&i) = index.get(f) {
            nodes[i].entry_test = true;
        }
    }

    clock.lap("entries");

    // 8. Graph and mark-and-sweep, two passes (SPEC section 4).
    let graph = Graph::build(nodes);
    let seeds_prod: Vec<usize> = production_entries
        .iter()
        .filter_map(|f| index.get(f).copied())
        .collect();
    let seeds_all: Vec<usize> = seeds_prod
        .iter()
        .copied()
        .chain(test_entry_list.iter().filter_map(|f| index.get(f).copied()))
        .collect();
    let (alive_prod, _) = graph.reach(&seeds_prod);
    let (alive_all, parent) = graph.reach(&seeds_all);
    let prod_entry: Vec<bool> = graph.files.iter().map(|f| f.entry_prod).collect();
    let all_entry: Vec<bool> = graph
        .files
        .iter()
        .map(|f| f.entry_prod || f.entry_test)
        .collect();
    let usage_prod = symbols::compute(&graph, &alive_prod, &prod_entry);
    let usage_all = symbols::compute(&graph, &alive_all, &all_entry);

    clock.lap("graph and sweep");

    // 9. Nest and dependency analysis.
    let nest_active = match config.nest_mode {
        NestMode::Off => false,
        NestMode::On => true,
        NestMode::Auto => nest::detect(&packages),
    };

    let mut issues: Vec<Issue> = Vec::new();
    let pkg_dirs: BTreeMap<String, String> = packages
        .iter()
        .filter_map(|p| p.name.clone().map(|n| (n, p.dir.clone())))
        .collect();

    // Files that import each file. For a dead file every importer is dead too,
    // so they form the `<` relation in the agent format: X is dead only because Y is.
    let mut importers: Vec<Vec<usize>> = vec![Vec::new(); graph.files.len()];
    for (i, f) in graph.files.iter().enumerate() {
        for t in f.resolved.values() {
            if let Target::File(j) = t {
                importers[*j].push(i);
            }
        }
    }

    for (i, f) in graph.files.iter().enumerate() {
        if f.ignored || f.is_dts {
            continue;
        }
        let pkg = &packages[f.pkg];
        let dir = Some(pkg.dir.as_str());
        if !alive_all[i] {
            let near_dyn = dyn_unknown_dirs.contains(dir_of(&f.rel));
            if let Some(sev) = config.severity(Code::UnusedFile, dir, &pkg_dirs) {
                let mut issue =
                    Issue::new(Code::UnusedFile, &f.rel, "no entry point reaches this file");
                let mut names: Vec<&str> = importers[i]
                    .iter()
                    .map(|&j| graph.files[j].rel.as_str())
                    .collect();
                names.sort_unstable();
                names.dedup();
                if !names.is_empty() {
                    let shown = names.iter().take(3).copied().collect::<Vec<_>>().join(",");
                    issue.related = Some(if names.len() > 3 {
                        format!("{shown},+{}", names.len() - 3)
                    } else {
                        shown
                    });
                }
                issue.severity = sev;
                issue.line = 1;
                issue.col = 1;
                issue.end_line = 1;
                if near_dyn {
                    issue.confidence = Confidence::Medium;
                    issue.tag = Some("near-dynamic-import");
                    issue.reason = "no entry point reaches this file, and a dynamic import in the same folder cannot be resolved".into();
                }
                // An ORM loader that is not traced may still load it. This wins over near_dyn.
                if orm::is_convention(&f.rel) {
                    issue.confidence = Confidence::Low;
                    issue.tag = Some("orm-convention");
                    issue.reason = "no entry point reaches this file; its name is an ORM convention, and its loader is not traced".into();
                }
                issues.push(issue);
            }
            continue;
        }
        if !alive_prod[i] {
            // Reached only from test entries.
            if !f.is_test
                && let Some(sev) = config.severity(Code::TestOnly, dir, &pkg_dirs)
            {
                let mut issue =
                    Issue::new(Code::TestOnly, &f.rel, "only test files import this file");
                issue.severity = sev;
                issue.line = 1;
                issue.col = 1;
                issue.end_line = 1;
                issues.push(issue);
            }
            continue;
        }
        if f.entry_prod || f.is_test || f.facts.cjs_exports || f.facts.parse_errors > 0 {
            continue;
        }
        // Declaration merging (an interface and a namespace with one name) gives two
        // export facts for one symbol. Report it once, at the first declaration.
        let mut reported: BTreeSet<&str> = BTreeSet::new();
        for e in &f.facts.exports {
            if e.suppressed || !reported.insert(e.exported.as_str()) {
                continue;
            }
            if config_ignores_export(&config, &f.rel, &e.exported) {
                continue;
            }
            if usage_prod.is_used(i, &e.exported) {
                continue;
            }
            let (code, reason) = if usage_all.is_used(i, &e.exported) {
                (Code::TestOnly, "only test files use this export")
            } else if let (ExportKind::Local(Some(local)), true) = (&e.kind, true) {
                if f.facts.local_refs.get(local).copied().unwrap_or(0) > 0 {
                    (
                        Code::UnnecessaryExport,
                        "used only inside this file, so the export keyword can go",
                    )
                } else if e.type_only {
                    (Code::UnusedTypeExport, "type is exported but never used")
                } else {
                    (Code::UnusedExport, "exported but never used")
                }
            } else if e.type_only {
                (Code::UnusedTypeExport, "type is exported but never used")
            } else {
                (Code::UnusedExport, "exported but never used")
            };
            let Some(sev) = config.severity(code, dir, &pkg_dirs) else {
                continue;
            };
            let mut issue = Issue::new(code, &f.rel, reason);
            issue.severity = sev;
            issue.symbol = Some(e.exported.clone());
            issue.line = e.line;
            issue.col = e.col;
            issue.end_line = e.end_line;
            issues.push(issue);
        }
    }

    // Unresolved relative and alias imports, in files that are alive.
    for (i, f) in graph.files.iter().enumerate() {
        if f.ignored || !alive_all[i] {
            continue;
        }
        let dir = Some(packages[f.pkg].dir.as_str());
        for spec in &f.facts.specifiers {
            if f.target(spec) != Some(&Target::Unresolved) {
                continue;
            }
            let Some(sev) = config.severity(Code::UnresolvedImport, dir, &pkg_dirs) else {
                continue;
            };
            let mut issue = Issue::new(
                Code::UnresolvedImport,
                &f.rel,
                format!("cannot find {spec}"),
            );
            issue.severity = sev;
            issue.symbol = Some(spec.clone());
            let (line, col) = f
                .facts
                .imports
                .iter()
                .find(|imp| &imp.from == spec)
                .map(|imp| (imp.line, imp.col))
                .or_else(|| {
                    f.facts
                        .dynamic
                        .iter()
                        .find(|d| matches!(&d.spec, DynSpec::Static(s) if s == spec))
                        .map(|d| (d.line, d.col))
                })
                .unwrap_or((1, 1));
            issue.line = line;
            issue.col = col;
            issue.end_line = line;
            issues.push(issue);
        }
    }

    let dep = deps::analyze(&graph, &packages, &alive_all, &root, &config, nest_active);
    issues.extend(dep.issues);
    warnings.extend(dep.warnings.into_iter().map(|m| Warning {
        file: None,
        message: m,
    }));

    if nest_active {
        let alive = if production { &alive_prod } else { &alive_all };
        let n = nest::analyze(&graph, alive, &packages, &config);
        issues.extend(n.issues);
        warnings.extend(n.warnings.into_iter().map(|m| Warning {
            file: None,
            message: m,
        }));
    }

    // Drop issues whose rule resolves to "off" was handled above. Sort for determinism.
    issues.sort_by(|a, b| {
        (&a.file, a.line, a.col, a.code, &a.symbol)
            .cmp(&(&b.file, b.line, b.col, b.code, &b.symbol))
    });
    warnings.sort_by(|a, b| (&a.file, &a.message).cmp(&(&b.file, &b.message)));

    clock.lap("nest, dependencies and symbol issues");

    let file_count = graph.files.len();
    let workspaces = packages
        .iter()
        .filter(|p| !p.dir.is_empty())
        .map(|p| Workspace {
            name: p.name.clone(),
            dir: p.dir.clone(),
        })
        .collect();
    Ok(Analysis {
        issues,
        warnings,
        files: file_count,
        production_entries,
        test_entries: test_entry_list,
        graph,
        alive_prod,
        alive_all,
        parent,
        usage_prod,
        usage_all,
        min_confidence: config.min_confidence,
        production,
        nest_active,
        workspaces,
        timings: clock.steps,
    })
}

fn strip_ext(rel: &str) -> &str {
    match rel.rsplit_once('.') {
        Some((stem, _)) if !stem.ends_with('/') => stem,
        _ => rel,
    }
}

/// `ignoreExports` maps a glob of files to export names to leave alone.
fn config_ignores_export(config: &Config, rel: &str, name: &str) -> bool {
    config.file.ignore_exports.iter().any(|(glob, names)| {
        let matches = globset::Glob::new(glob.trim_start_matches("./"))
            .ok()
            .map(|g| g.compile_matcher().is_match(rel))
            .unwrap_or(false);
        matches && (names.iter().any(|n| n == name) || names.iter().any(|n| n == "*"))
    })
}
