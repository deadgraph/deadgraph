//! NestJS dependency-injection analysis (SPEC section 9).
//!
//! A provider is alive when a live class needs it, or when it is a root: it has
//! a lifecycle hook, a decorator the framework calls, or a decorator we do not
//! recognise. Needs come from constructor and property injection, `@Inject`
//! tokens, factory `inject` arrays, `useClass` and `useExisting` targets,
//! runtime lookups (`moduleRef.get(X)`), and guards, pipes, interceptors and
//! filters named in `@UseGuards` and its siblings. `APP_*` providers are always
//! alive. Providers are read only from `@Module` arrays that are fully static.
//!
//! Identities are strings. A class is `c|<file index>|<name>`. A token is
//! `t|<file index>|<name>`, a string constant is `s|<text>`, and a name from a
//! package is `x|<package>|<name>`. Injection and registration must match exactly.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::Path;

use serde_json::Value;

use crate::config::Config;
use crate::facts::{ClassFact, DecoratorFact, ExportKind, ImportName, Val};
use crate::graph::{Graph, Target};
use crate::issue::{Code, Confidence, Issue};
use crate::manifest::Package;

/// Class decorators that do not make a class alive by themselves.
const NEUTRAL_CLASS_DECORATORS: [&str; 3] = ["Injectable", "Module", "Global"];
/// Base classes whose subclasses register themselves when constructed (`extends PassportStrategy(...)`).
const SELF_REGISTERING_BASES: [&str; 1] = ["PassportStrategy"];
/// Decorators whose arguments are classes the framework instantiates.
const USE_DECORATORS: [&str; 4] = ["UseGuards", "UseInterceptors", "UsePipes", "UseFilters"];
/// Global providers that the framework always instantiates.
const APP_TOKENS: [&str; 4] = ["APP_GUARD", "APP_INTERCEPTOR", "APP_PIPE", "APP_FILTER"];
/// File extensions that an entry from `nest-cli.json` may have.
const EXTS: [&str; 6] = ["ts", "tsx", "js", "jsx", "mjs", "cjs"];

/// Detection from package.json: the project depends on `@nestjs/core`.
pub fn detect(packages: &[Package]) -> bool {
    packages.iter().any(|p| {
        ["dependencies", "devDependencies"]
            .iter()
            .any(|k| p.json.get(*k).and_then(|v| v.get("@nestjs/core")).is_some())
    })
}

/// Entry files named by `nest-cli.json`: the root `sourceRoot` and `entryFile`,
/// plus one per entry in `projects`, which is how monorepos are described.
/// A missing file or a missing field means no entry from that source.
pub fn entries(root: &Path, files: &BTreeSet<String>) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(root.join("nest-cli.json")) else {
        return vec![];
    };
    let Ok(json) = serde_json::from_str::<Value>(&text) else {
        return vec![];
    };
    let mut pairs = vec![(
        json.get("sourceRoot")
            .and_then(Value::as_str)
            .unwrap_or("src"),
        json.get("entryFile")
            .and_then(Value::as_str)
            .unwrap_or("main"),
    )];
    if let Some(projects) = json.get("projects").and_then(Value::as_object) {
        for p in projects.values() {
            if let Some(sr) = p.get("sourceRoot").and_then(Value::as_str) {
                pairs.push((
                    sr,
                    p.get("entryFile").and_then(Value::as_str).unwrap_or("main"),
                ));
            }
        }
    }
    let mut out = BTreeSet::new();
    for (source_root, entry) in pairs {
        let base = format!(
            "{}/{}",
            source_root.trim_matches('/').trim_start_matches("./"),
            entry.trim_start_matches("./")
        );
        for ext in EXTS {
            let candidate = format!("{base}.{ext}");
            if files.contains(&candidate) {
                out.insert(candidate);
                break;
            }
        }
    }
    out.into_iter().collect()
}

pub struct NestOutput {
    pub issues: Vec<Issue>,
    pub warnings: Vec<String>,
}

/// One way a module makes a provider available.
#[derive(Debug, Clone)]
struct Registration {
    /// Identity that consumers inject.
    token: String,
    /// Classes or tokens that produce the instance: `useClass`, `useExisting`, or the token itself.
    impls: Vec<String>,
    /// Factory `inject` dependencies, needed when the token is needed.
    deps: Vec<String>,
    /// The registration is `APP_GUARD` and its friends.
    always: bool,
    /// Plain class registration: the class is its own token.
    plain: bool,
    /// Module that made the registration: file index.
    module_fi: usize,
    module_line: u32,
    module_col: u32,
    module_end_line: u32,
}

/// What a class depends on.
enum Inj {
    Id(String),
    /// An unresolved name. It matches a provider whose simple name is the same.
    Loose(String),
    /// A token or type the analysis could not read at all.
    Unknown,
}

/// Something that depends on an identity, for the `related` field.
#[derive(Clone)]
enum Dependent {
    Class(String),
    Reg(usize),
}

struct Ctx<'a> {
    g: &'a Graph,
    classes: BTreeMap<String, (usize, &'a ClassFact)>,
}

impl<'a> Ctx<'a> {
    fn new(g: &'a Graph) -> Self {
        let mut classes = BTreeMap::new();
        for (fi, f) in g.files.iter().enumerate() {
            for c in &f.facts.classes {
                if !c.name.is_empty() {
                    classes.insert(format!("c|{fi}|{}", c.name), (fi, c));
                }
            }
        }
        Ctx { g, classes }
    }

    /// Identity of an exported name of file `fi`, following re-exports.
    fn export_id(&self, fi: usize, name: &str, depth: u8) -> Option<String> {
        if depth > 8 {
            return None;
        }
        let f = &self.g.files[fi];
        if let Some(e) = f.facts.exports.iter().find(|e| e.exported == name) {
            return match &e.kind {
                ExportKind::Local(Some(local)) => self.name_id(fi, local, depth + 1),
                ExportKind::Local(None) | ExportKind::ReNamespace { .. } => None,
                ExportKind::ReNamed { from, name: inner } => match f.target(from)? {
                    Target::File(t) => self.export_id(*t, inner, depth + 1),
                    Target::Package { name: pkg, .. } => Some(format!("x|{pkg}|{inner}")),
                    _ => None,
                },
            };
        }
        if name != "default" {
            for spec in &f.facts.stars {
                if let Some(Target::File(t)) = f.target(spec)
                    && let Some(id) = self.export_id(*t, name, depth + 1)
                {
                    return Some(id);
                }
            }
        }
        None
    }

    /// Identity of a name visible in file `fi`: an import, or a declaration in the file.
    fn name_id(&self, fi: usize, name: &str, depth: u8) -> Option<String> {
        if depth > 8 {
            return None;
        }
        let f = &self.g.files[fi];
        if let Some(imp) = f.facts.imports.iter().find(|i| i.local == name) {
            let t = f.target(&imp.from)?;
            return match (&imp.name, t) {
                (ImportName::Named(n), Target::File(t)) => self.export_id(*t, n, depth + 1),
                (ImportName::Default, Target::File(t)) => self.export_id(*t, "default", depth + 1),
                (ImportName::Named(n), Target::Package { name: pkg, .. }) => {
                    Some(format!("x|{pkg}|{n}"))
                }
                (ImportName::Default, Target::Package { name: pkg, .. }) => {
                    Some(format!("x|{pkg}|default"))
                }
                _ => None,
            };
        }
        if self.classes.contains_key(&format!("c|{fi}|{name}")) {
            return Some(format!("c|{fi}|{name}"));
        }
        if let Some((_, text)) = f.facts.str_consts.iter().find(|(n, _)| n == name) {
            return Some(format!("s|{text}"));
        }
        Some(format!("t|{fi}|{name}"))
    }

    /// Identity of an injection token or provider expression.
    fn val_id(&self, fi: usize, v: &Val) -> Option<String> {
        match v {
            Val::Str(s) => Some(format!("s|{s}")),
            Val::Ident(n) => self.name_id(fi, n, 0),
            Val::Member(m) => {
                let (ns, member) = m.split_once('.')?;
                let f = &self.g.files[fi];
                let imp = f
                    .facts
                    .imports
                    .iter()
                    .find(|i| i.local == ns && matches!(i.name, ImportName::Namespace))?;
                match f.target(&imp.from)? {
                    Target::File(t) => self.export_id(*t, member, 0),
                    _ => None,
                }
            }
            Val::Call { callee, args } if callee == "forwardRef" => {
                args.first().and_then(|a| self.val_id(fi, a))
            }
            // `new X()` and `X(...)`: the class or function named.
            Val::Call { callee, .. } if !callee.is_empty() => self.name_id(fi, callee, 0),
            _ => None,
        }
    }

    /// Identity of a type annotation: `Foo` or `ns.Foo`.
    fn type_id(&self, fi: usize, ty: &str) -> Option<String> {
        if ty.contains('.') {
            self.val_id(fi, &Val::Member(ty.to_string()))
        } else {
            self.name_id(fi, ty, 0)
        }
    }

    /// What one injection point needs: an `@Inject` token, or else the type.
    fn injection(&self, fi: usize, token: Option<&Val>, ty: Option<&str>) -> Option<Inj> {
        if let Some(v) = token
            && !matches!(v, Val::Other)
        {
            return Some(match self.val_id(fi, v) {
                Some(id) => Inj::Id(id),
                None => match loose_name(v) {
                    Some(n) => Inj::Loose(n),
                    None => Inj::Unknown,
                },
            });
        }
        let ty = ty?;
        Some(match self.type_id(fi, ty) {
            Some(id) => Inj::Id(id),
            None => Inj::Loose(ty.rsplit('.').next().unwrap_or(ty).to_string()),
        })
    }

    /// Everything a class injects: constructor parameters and `@Inject` properties.
    fn injections(&self, fi: usize, c: &ClassFact) -> Vec<Inj> {
        let ctor = c
            .ctor_params
            .iter()
            .filter_map(|p| self.injection(fi, p.inject.as_ref(), p.type_name.as_deref()));
        let props = c
            .prop_injects
            .iter()
            .filter_map(|(ty, tok)| self.injection(fi, Some(tok), ty.as_deref()));
        ctor.chain(props).collect()
    }
}

/// Last segment of an expression that names something, for loose matching.
fn loose_name(v: &Val) -> Option<String> {
    match v {
        Val::Ident(n) => Some(n.clone()),
        Val::Member(m) => m.rsplit('.').next().map(String::from),
        Val::Call { callee, .. } if !callee.is_empty() => {
            callee.rsplit('.').next().map(String::from)
        }
        _ => None,
    }
}

/// The simple name of an identity, for matching loose names and messages.
fn simple(id: &str) -> String {
    if let Some(v) = id.strip_prefix("s|") {
        return v.to_string();
    }
    id.rsplit('|').next().unwrap_or(id).to_string()
}

fn prop<'v>(obj: &'v [(String, Val)], key: &str) -> Option<&'v Val> {
    obj.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// Every property of an array value, or None when the array is not static.
fn static_items(v: &Val) -> Option<&[Val]> {
    match v {
        Val::Array(items) if items.iter().all(|i| !matches!(i, Val::Other)) => Some(items),
        _ => None,
    }
}

/// A `@Module` argument object: `{ providers, exports, imports, ... }`.
fn module_decorator(c: &ClassFact) -> Option<&DecoratorFact> {
    c.decorators.iter().find(|d| d.name == "Module")
}

fn is_library(pkg: &Package) -> bool {
    pkg.json.get("private").and_then(Value::as_bool) != Some(true)
        && (pkg.json.get("main").is_some() || pkg.json.get("exports").is_some())
}

/// Reads the registrations of one module. Returns None when the list is not static.
fn registrations(
    ctx: &Ctx,
    fi: usize,
    providers: &[Val],
    module: (u32, u32, u32),
) -> Option<Vec<Registration>> {
    let mut out = Vec::new();
    for item in providers {
        let (token, impls, deps, always, plain) = match item {
            Val::Object(props) => {
                let provide = prop(props, "provide")?;
                let token = ctx.val_id(fi, provide)?;
                // Judged by what the name resolves to, so an alias of APP_GUARD still counts.
                let always = token
                    .strip_prefix("x|@nestjs/core|")
                    .is_some_and(|n| APP_TOKENS.contains(&n));
                let mut impls = Vec::new();
                let mut deps = Vec::new();
                if let Some(v) = prop(props, "useClass").or(prop(props, "useExisting")) {
                    impls.push(ctx.val_id(fi, v)?);
                } else if prop(props, "useFactory").is_some() {
                    // The factory itself is not a class. Its `inject` list is what it needs.
                    if let Some(Val::Array(items)) = prop(props, "inject") {
                        for d in items {
                            deps.push(ctx.val_id(fi, d)?);
                        }
                    }
                } else if prop(props, "useValue").is_none() {
                    return None;
                }
                if impls.is_empty() {
                    impls.push(token.clone());
                }
                (token, impls, deps, always, false)
            }
            Val::Ident(_) | Val::Member(_) | Val::Call { .. } => {
                let id = ctx.val_id(fi, item)?;
                (id.clone(), vec![id.clone()], vec![], false, true)
            }
            _ => return None,
        };
        out.push(Registration {
            token,
            impls,
            deps,
            always,
            plain,
            module_fi: fi,
            module_line: module.0,
            module_col: module.1,
            module_end_line: module.2,
        });
    }
    Some(out)
}

pub fn analyze(g: &Graph, alive: &[bool], packages: &[Package], config: &Config) -> NestOutput {
    let ctx = Ctx::new(g);
    let mut warnings = Vec::new();
    let mut issues = Vec::new();
    let mut uncertain = false;

    // Modules: their registrations and exports, for fully static modules only.
    let mut regs: Vec<Registration> = Vec::new();
    // Export identities per module, with the module's class id and global flag.
    let mut exports: Vec<(usize, String, String, Vec<String>, bool, bool)> = Vec::new();
    // Module classes first, so that an export naming another module is recognised.
    let mut module_ids: HashSet<String> = HashSet::new();
    for (fi, f) in g.files.iter().enumerate() {
        if alive[fi] {
            for c in &f.facts.classes {
                if module_decorator(c).is_some() {
                    module_ids.insert(format!("c|{fi}|{}", c.name));
                }
            }
        }
    }

    for (fi, f) in g.files.iter().enumerate() {
        if !alive[fi] {
            continue;
        }
        for c in &f.facts.classes {
            let Some(md) = module_decorator(c) else {
                continue;
            };
            let class_id = format!("c|{fi}|{}", c.name);
            let Some(Val::Object(obj)) = md.args.first() else {
                // `@Module()` with no static object: nothing to read, nothing to report.
                continue;
            };
            let loc = (c.line, c.col, c.end_line);
            let global = c.decorators.iter().any(|d| d.name == "Global");
            let mut module_regs = Vec::new();
            let mut static_ok = true;

            // Providers from the module itself and from `forRoot({ providers })` calls in imports.
            let mut provider_lists: Vec<&Val> = Vec::new();
            if let Some(v) = prop(obj, "providers") {
                provider_lists.push(v);
            }
            if let Some(Val::Array(imports)) = prop(obj, "imports") {
                for imp in imports {
                    if let Val::Call { args, .. } = imp {
                        for a in args {
                            if let Val::Object(o) = a
                                && let Some(p) = prop(o, "providers")
                            {
                                provider_lists.push(p);
                            }
                        }
                    }
                }
            }
            for list in provider_lists {
                match static_items(list) {
                    Some(items) => match registrations(&ctx, fi, items, loc) {
                        Some(r) => module_regs.extend(r),
                        None => static_ok = false,
                    },
                    None => static_ok = false,
                }
            }
            if !static_ok {
                warnings.push(format!(
                    "nest: providers of module {} in {} are not static; the module is skipped",
                    c.name, f.rel
                ));
                continue;
            }
            regs.extend(module_regs);

            let exp_ids = match prop(obj, "exports") {
                None => Some(vec![]),
                Some(v) => static_items(v).and_then(|items| {
                    items
                        .iter()
                        .map(|i| ctx.val_id(fi, i).filter(|id| !module_ids.contains(id)))
                        .collect::<Option<Vec<_>>>()
                }),
            };
            match exp_ids {
                Some(ids) => exports.push((fi, class_id, c.name.clone(), ids, global, true)),
                None => exports.push((fi, class_id, c.name.clone(), vec![], global, false)),
            }
        }
    }

    let reg_by_token: HashMap<String, Vec<usize>> = {
        let mut m: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, r) in regs.iter().enumerate() {
            m.entry(r.token.clone()).or_default().push(i);
        }
        m
    };

    // Injections of every class in an alive file, and which of them are roots.
    let mut injections: HashMap<String, Vec<Inj>> = HashMap::new();
    let mut root_live: HashSet<String> = HashSet::new();
    let mut needs_roots: Vec<String> = Vec::new();
    for (id, (fi, c)) in &ctx.classes {
        if !alive[*fi] {
            continue;
        }
        let inj = ctx.injections(*fi, c);
        if inj.iter().any(|i| matches!(i, Inj::Unknown)) {
            uncertain = true;
        }
        injections.insert(id.clone(), inj);
        // A class that extends a registering base is live without an injection: it
        // registers itself when it is constructed, as a Passport strategy does.
        let class_roots = c.lifecycle
            || c.decorators
                .iter()
                .any(|d| !NEUTRAL_CLASS_DECORATORS.contains(&d.name.as_str()))
            || !c.member_decorators.is_empty()
            || c.extends_call
                .as_deref()
                .is_some_and(|b| SELF_REGISTERING_BASES.contains(&b));
        if class_roots {
            root_live.insert(id.clone());
        }
        for d in c.decorators.iter().chain(c.member_decorators.iter()) {
            if USE_DECORATORS.contains(&d.name.as_str()) {
                for a in &d.args {
                    if let Some(n) = ctx.val_id(*fi, a) {
                        needs_roots.push(n);
                    }
                }
            }
        }
    }

    // Runtime lookups: `moduleRef.get(X)` makes X alive wherever it is named.
    for (fi, f) in g.files.iter().enumerate() {
        if !alive[fi] {
            continue;
        }
        for name in &f.facts.dynamic_lookups {
            if let Some(id) = ctx.name_id(fi, name, 0) {
                needs_roots.push(id);
            }
        }
    }

    // Fixpoint: needed identities, live classes, and loose names.
    let mut needed: HashSet<String> = HashSet::new();
    let mut live: HashSet<String> = HashSet::new();
    let mut loose: HashSet<String> = HashSet::new();
    let mut work: VecDeque<String> = VecDeque::new();

    // Class ids in `live` are alive as consumers. Needed identities are a subset of what is used.
    let mark_class = |id: &str, live: &mut HashSet<String>, work: &mut VecDeque<String>| {
        if injections.contains_key(id) && live.insert(id.to_string()) {
            work.push_back(id.to_string());
        }
    };

    let need = |id: &str, needed: &mut HashSet<String>, work: &mut VecDeque<String>| {
        if needed.insert(id.to_string()) {
            work.push_back(format!("need|{id}"));
        }
    };

    for id in root_live.iter().cloned().collect::<Vec<_>>() {
        mark_class(&id, &mut live, &mut work);
    }
    for id in &needs_roots {
        need(id, &mut needed, &mut work);
    }

    loop {
        while let Some(item) = work.pop_front() {
            if let Some(id) = item.strip_prefix("need|") {
                // A needed class is alive as a consumer; a needed token brings its providers.
                if id.starts_with("c|") {
                    mark_class(id, &mut live, &mut work);
                }
                for &ri in reg_by_token.get(id).into_iter().flatten() {
                    let r = &regs[ri];
                    for imp in &r.impls {
                        need(imp, &mut needed, &mut work);
                    }
                    for dep in &r.deps {
                        need(dep, &mut needed, &mut work);
                    }
                }
            } else {
                // A live class injects its dependencies.
                let Some(list) = injections.get(&item) else {
                    continue;
                };
                let mut next = Vec::new();
                for i in list {
                    match i {
                        Inj::Id(id) => next.push(id.clone()),
                        Inj::Loose(n) => {
                            loose.insert(n.clone());
                        }
                        Inj::Unknown => {}
                    }
                }
                for id in next {
                    need(&id, &mut needed, &mut work);
                }
            }
        }
        // A loose name matches a provider with that simple name. Repeat until nothing changes.
        let mut changed = false;
        for token in reg_by_token.keys() {
            if needed.contains(token) {
                continue;
            }
            if loose.contains(&simple(token)) {
                need(token, &mut needed, &mut work);
                changed = true;
            }
        }
        if !changed && work.is_empty() {
            break;
        }
    }
    if !loose.is_empty() {
        uncertain = true;
    }

    // A registration is alive when its token is needed, it is an APP_* provider,
    // or its implementation is a class alive without injection (a decorator or hook).
    let reg_live = |r: &Registration| -> bool {
        r.always || needed.contains(&r.token) || r.impls.iter().any(|i| root_live.contains(i))
    };

    // Dependents, to name the dead thing that made a dead provider look used.
    let mut dependents: HashMap<String, Vec<Dependent>> = HashMap::new();
    for (id, list) in &injections {
        for i in list {
            if let Inj::Id(dep) = i {
                dependents
                    .entry(dep.clone())
                    .or_default()
                    .push(Dependent::Class(id.clone()));
            }
        }
    }
    for (ri, r) in regs.iter().enumerate() {
        for dep in &r.deps {
            dependents
                .entry(dep.clone())
                .or_default()
                .push(Dependent::Reg(ri));
        }
    }
    let dependent_name = |d: &Dependent| -> (String, bool) {
        match d {
            Dependent::Class(id) => (simple(id), !live.contains(id)),
            Dependent::Reg(ri) => (simple(&regs[*ri].token), !reg_live(&regs[*ri])),
        }
    };

    let confidence = if uncertain {
        Confidence::Medium
    } else {
        Confidence::High
    };
    let severity_of = |code: Code| config.severity(code, None, &BTreeMap::new());

    // nest-unused-provider.
    let mut reported: BTreeSet<(String, u32, u32, String)> = BTreeSet::new();
    for r in &regs {
        if reg_live(r) {
            continue;
        }
        let (file_fi, line, col, end_line, symbol, reason) = if r.plain {
            let Some((cfi, cfact)) = ctx.classes.get(&r.token) else {
                continue;
            };
            if !alive[*cfi] {
                continue;
            }
            (
                *cfi,
                cfact.line,
                cfact.col,
                cfact.end_line,
                simple(&r.token),
                format!(
                    "{} is registered as a provider, but no live code injects it",
                    simple(&r.token)
                ),
            )
        } else {
            // A token record is reported only for a token this project owns.
            if r.token.starts_with("x|") {
                continue;
            }
            (
                r.module_fi,
                r.module_line,
                r.module_col,
                r.module_end_line,
                simple(&r.token),
                format!(
                    "provider token {} is registered, but no live code injects it",
                    simple(&r.token)
                ),
            )
        };
        let file = g.files[file_fi].rel.clone();
        if g.files[file_fi].ignored || !reported.insert((file.clone(), line, col, symbol.clone())) {
            continue;
        }
        let Some(sev) = severity_of(Code::NestUnusedProvider) else {
            continue;
        };
        let mut issue = Issue::new(Code::NestUnusedProvider, &file, reason);
        issue.severity = sev;
        issue.confidence = confidence;
        issue.line = line;
        issue.col = col;
        issue.end_line = end_line;
        issue.symbol = Some(symbol);
        issue.related = dependents
            .get(&r.token)
            .into_iter()
            .flatten()
            .map(dependent_name)
            .find(|(_, dead)| *dead)
            .map(|(n, _)| n);
        issues.push(issue);
    }

    // nest-unused-module-export.
    for (fi, class_id, module_name, ids, global, static_exports) in &exports {
        if !static_exports || *global || !alive[*fi] {
            continue;
        }
        let pkg = &packages[g.files[*fi].pkg];
        if is_library(pkg) {
            continue;
        }
        let own: HashSet<&str> = regs
            .iter()
            .filter(|r| r.module_fi == *fi)
            .map(|r| r.token.as_str())
            .collect();
        for id in ids {
            let mut used = false;
            let mut dead_user: Option<String> = None;
            for d in dependents.get(id).into_iter().flatten() {
                match d {
                    Dependent::Class(cid) => {
                        if own.contains(cid.as_str()) {
                            continue;
                        }
                        if live.contains(cid) {
                            used = true;
                        } else if dead_user.is_none() {
                            dead_user = Some(simple(cid));
                        }
                    }
                    Dependent::Reg(ri) => {
                        let r = &regs[*ri];
                        if r.module_fi == *fi {
                            continue;
                        }
                        if reg_live(r) {
                            used = true;
                        } else if dead_user.is_none() {
                            dead_user = Some(simple(&r.token));
                        }
                    }
                }
            }
            if used {
                continue;
            }
            let file = g.files[*fi].rel.clone();
            let Some(sev) = severity_of(Code::NestUnusedModuleExport) else {
                continue;
            };
            let Some((_, cls)) = ctx.classes.get(class_id) else {
                continue;
            };
            let mut issue = Issue::new(
                Code::NestUnusedModuleExport,
                &file,
                format!(
                    "module {module_name} exports {}, but no module outside it injects it",
                    simple(id)
                ),
            );
            issue.severity = sev;
            issue.confidence = confidence;
            issue.line = cls.line;
            issue.col = cls.col;
            issue.end_line = cls.end_line;
            issue.symbol = Some(simple(id));
            issue.related = dead_user;
            issues.push(issue);
        }
    }

    NestOutput { issues, warnings }
}
