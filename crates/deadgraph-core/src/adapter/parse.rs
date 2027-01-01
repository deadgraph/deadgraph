//! Oxc parser adapter. Extracts owned [`FileFacts`] from one file and drops
//! the arena before returning, so no Oxc lifetime escapes this module.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, walk};
use oxc_parser::{ParseOptions, Parser};
use oxc_semantic::SemanticBuilder;
use oxc_span::{GetSpan, SourceType, Span};
use oxc_syntax::module_record::{
    ExportExportName, ExportImportName, ExportLocalName, ImportImportName,
};

use crate::facts::*;

/// JS string value to Rust `String`. Lone surrogates are kept via Display.
fn jstr(s: oxc_str::JSStr) -> String {
    s.as_str()
        .map(String::from)
        .unwrap_or_else(|| s.display().to_string())
}

fn pname(n: &oxc_ast::StaticPropertyName) -> String {
    n.as_str()
        .map(String::from)
        .unwrap_or_else(|| n.display().to_string())
}

/// Maps byte offsets to 1-based line and column.
struct Lines {
    starts: Vec<usize>,
}

impl Lines {
    fn new(src: &str) -> Self {
        let mut starts = vec![0];
        for (i, b) in src.bytes().enumerate() {
            if b == b'\n' {
                starts.push(i + 1);
            }
        }
        Lines { starts }
    }

    fn pos(&self, offset: u32) -> (u32, u32) {
        let o = offset as usize;
        let idx = match self.starts.binary_search(&o) {
            Ok(i) => i,
            Err(i) => i - 1,
        };
        ((idx + 1) as u32, (o - self.starts[idx] + 1) as u32)
    }

    fn line(&self, offset: u32) -> u32 {
        self.pos(offset).0
    }
}

fn tsname(n: &TSTypeName) -> Option<String> {
    match n {
        TSTypeName::IdentifierReference(id) => Some(id.name.to_string()),
        TSTypeName::QualifiedName(q) => {
            let left = tsname(&q.left)?;
            Some(format!("{left}.{}", q.right.name))
        }
        _ => None,
    }
}

fn type_name(ty: &TSType) -> Option<String> {
    match ty {
        TSType::TSTypeReference(r) => tsname(&r.type_name),
        _ => None,
    }
}

fn dotted(e: &Expression) -> Option<String> {
    match e {
        Expression::Identifier(id) => Some(id.name.to_string()),
        Expression::StaticMemberExpression(m) => {
            Some(format!("{}.{}", dotted(&m.object)?, m.property.name))
        }
        Expression::ParenthesizedExpression(p) => dotted(&p.expression),
        _ => None,
    }
}

fn val(e: &Expression) -> Val {
    match e {
        Expression::Identifier(id) => Val::Ident(id.name.to_string()),
        Expression::StringLiteral(s) => Val::Str(jstr(s.value)),
        Expression::StaticMemberExpression(_) => dotted(e).map(Val::Member).unwrap_or(Val::Other),
        Expression::ArrayExpression(a) => Val::Array(
            a.elements
                .iter()
                .map(|el| el.as_expression().map(val).unwrap_or(Val::Other))
                .collect(),
        ),
        Expression::ObjectExpression(o) => Val::Object(
            o.properties
                .iter()
                .filter_map(|p| match p {
                    ObjectPropertyKind::ObjectProperty(p) => Some((
                        p.key.static_name().map(|n| pname(&n)).unwrap_or_default(),
                        val(&p.value),
                    )),
                    _ => None,
                })
                .collect(),
        ),
        Expression::CallExpression(c) => Val::Call {
            callee: dotted(&c.callee).unwrap_or_default(),
            args: c
                .arguments
                .iter()
                .map(|a| a.as_expression().map(val).unwrap_or(Val::Other))
                .collect(),
        },
        Expression::ArrowFunctionExpression(f) => {
            // `() => X` is read as X, so `forwardRef(() => Mod)` works.
            match &f.body {
                ArrowFunctionBody::FunctionBody(b) => match b.statements.first() {
                    Some(Statement::ExpressionStatement(s)) => val(&s.expression),
                    _ => Val::Other,
                },
                other => other.as_expression().map(val).unwrap_or(Val::Other),
            }
        }
        Expression::NewExpression(n) => Val::Call {
            callee: dotted(&n.callee).unwrap_or_default(),
            args: n
                .arguments
                .iter()
                .map(|a| a.as_expression().map(val).unwrap_or(Val::Other))
                .collect(),
        },
        Expression::ParenthesizedExpression(p) => val(&p.expression),
        Expression::TSAsExpression(t) => val(&t.expression),
        Expression::TSSatisfiesExpression(t) => val(&t.expression),
        _ => Val::Other,
    }
}

/// The text of a string literal, looking through `as`, `satisfies` and parentheses.
fn string_value(e: &Expression) -> Option<String> {
    match e {
        Expression::StringLiteral(s) => Some(jstr(s.value)),
        Expression::ParenthesizedExpression(p) => string_value(&p.expression),
        Expression::TSAsExpression(t) => string_value(&t.expression),
        Expression::TSSatisfiesExpression(t) => string_value(&t.expression),
        _ => None,
    }
}

fn decorator(d: &Decorator) -> DecoratorFact {
    match &d.expression {
        Expression::CallExpression(c) => DecoratorFact {
            name: dotted(&c.callee).unwrap_or_default(),
            args: c
                .arguments
                .iter()
                .map(|a| a.as_expression().map(val).unwrap_or(Val::Other))
                .collect(),
        },
        other => DecoratorFact {
            name: dotted(other).unwrap_or_default(),
            args: vec![],
        },
    }
}

const LIFECYCLE: [&str; 8] = [
    "onModuleInit",
    "onModuleDestroy",
    "onApplicationBootstrap",
    "onApplicationShutdown",
    "beforeApplicationShutdown",
    "onModuleBootstrap",
    "onBootstrap",
    "onShutdown",
];

fn class_fact(class: &Class, exported: bool, lines: &Lines) -> ClassFact {
    let mut ctor_params = Vec::new();
    let mut prop_injects = Vec::new();
    let mut member_decorators = Vec::new();
    let mut lifecycle = false;
    for el in &class.body.body {
        match el {
            ClassElement::MethodDefinition(m) => {
                if m.kind == MethodDefinitionKind::Constructor {
                    for p in &m.value.params.items {
                        let inject = p
                            .decorators
                            .iter()
                            .map(decorator)
                            .find(|d| d.name == "Inject")
                            .and_then(|d| d.args.into_iter().next());
                        ctor_params.push(ParamFact {
                            type_name: p
                                .type_annotation
                                .as_deref()
                                .and_then(|t| type_name(&t.type_annotation)),
                            inject,
                        });
                    }
                } else {
                    if let Some(n) = m.key.static_name()
                        && LIFECYCLE.contains(&pname(&n).as_str())
                    {
                        lifecycle = true;
                    }
                    for d in &m.decorators {
                        member_decorators.push(decorator(d));
                    }
                }
            }
            ClassElement::PropertyDefinition(p) => {
                for d in p.decorators.iter().map(decorator) {
                    if d.name == "Inject" {
                        let token = d.args.into_iter().next().unwrap_or(Val::Other);
                        prop_injects.push((
                            p.type_annotation
                                .as_deref()
                                .and_then(|t| type_name(&t.type_annotation)),
                            token,
                        ));
                    } else {
                        member_decorators.push(d);
                    }
                }
            }
            _ => {}
        }
    }
    let (line, col) = lines.pos(class.span.start);
    ClassFact {
        name: class
            .id
            .as_ref()
            .map(|i| i.name.to_string())
            .unwrap_or_default(),
        exported,
        line,
        col,
        end_line: lines.line(class.span.end),
        decorators: class.decorators.iter().map(decorator).collect(),
        ctor_params,
        prop_injects,
        member_decorators,
        lifecycle,
        extends_call: class.heritage.as_ref().and_then(|h| match &h.expression {
            Expression::CallExpression(call) => match &call.callee {
                Expression::Identifier(id) => Some(id.name.to_string()),
                _ => None,
            },
            _ => None,
        }),
    }
}

/// True when the comment block directly above `start` has `@public` or `deadgraph-ignore`.
fn suppressed_before(src: &str, comments: &[oxc_ast::Comment], start: u32) -> bool {
    let mut pos = start as usize;
    for c in comments.iter().rev() {
        let (cs, ce) = (c.span.start as usize, c.span.end as usize);
        if ce > pos {
            continue;
        }
        if !src[ce..pos].trim().is_empty() {
            break;
        }
        let text = &src[cs..ce];
        if text.contains("@public") || text.contains("deadgraph-ignore") {
            return true;
        }
        pos = cs;
    }
    false
}

struct Collector<'s> {
    ns_locals: HashSet<String>,
    dynamic: Vec<(DynSpec, u32)>,
    ns_members: Vec<(String, String)>,
    ns_escaped: BTreeSet<String>,
    export_list_spans: Vec<Span>,
    cjs_requires: Vec<(String, u32)>,
    /// `import('x').Name` in a type position: (specifier, name, offset).
    type_imports: Vec<(String, Option<String>, u32)>,
    cjs_exports: bool,
    dynamic_lookups: Vec<String>,
    orm_configs: Vec<Val>,
    _src: std::marker::PhantomData<&'s ()>,
}

/// `new DataSource(...)` and `TypeOrmModule.forRoot(...)`: the ORM setup that names
/// entity, migration and subscriber files.
fn is_orm_callee(callee: &Expression) -> bool {
    match callee {
        Expression::Identifier(id) => id.name.as_str() == "DataSource",
        Expression::StaticMemberExpression(m) => {
            matches!(m.property.name.as_str(), "forRoot" | "forRootAsync")
                && matches!(&m.object, Expression::Identifier(o) if o.name.as_str() == "TypeOrmModule")
        }
        _ => false,
    }
}

fn is_for_root_async(callee: &Expression) -> bool {
    matches!(callee, Expression::StaticMemberExpression(m) if m.property.name.as_str() == "forRootAsync")
}

fn unparen<'e>(mut e: &'e Expression<'e>) -> &'e Expression<'e> {
    while let Expression::ParenthesizedExpression(p) = e {
        e = &p.expression;
    }
    e
}

/// The value of the first `return` at the top level of a function body.
fn returned<'e>(body: &'e FunctionBody<'e>) -> Option<&'e Expression<'e>> {
    body.statements.iter().find_map(|st| match st {
        Statement::ReturnStatement(r) => r.argument.as_ref().map(unparen),
        _ => None,
    })
}

/// The object a factory returns: an arrow with an expression body, or an arrow or a
/// function with a block body.
fn factory_result<'e>(factory: &'e Expression<'e>) -> Option<&'e Expression<'e>> {
    match factory {
        Expression::ArrowFunctionExpression(f) => match &f.body {
            ArrowFunctionBody::FunctionBody(body) => returned(body),
            _ => f.body.as_expression().map(unparen),
        },
        Expression::FunctionExpression(f) => function_result(f),
        _ => None,
    }
}

fn function_result<'e>(f: &'e Function<'e>) -> Option<&'e Expression<'e>> {
    f.body.as_deref().and_then(returned)
}

/// `forRootAsync({ useFactory: () => ({ ... }) })`, and the method form
/// `useFactory() { return {...} }`: the objects the factories return.
fn factory_values(args: &[Argument]) -> Vec<Val> {
    let mut out = Vec::new();
    for a in args {
        let Some(Expression::ObjectExpression(o)) = a.as_expression() else {
            continue;
        };
        for p in &o.properties {
            let (key, result) = match p {
                ObjectPropertyKind::ObjectProperty(p) => (&p.key, factory_result(&p.value)),
                ObjectPropertyKind::MethodProperty(m) => (&m.key, function_result(&m.value)),
                ObjectPropertyKind::SpreadProperty(_) => continue,
            };
            if key.static_name().is_some_and(|n| n == "useFactory")
                && let Some(result) = result
            {
                out.push(val(result));
            }
        }
    }
    out
}

fn config_values(args: &[Argument]) -> Vec<Val> {
    args.iter()
        .filter_map(|a| a.as_expression().map(val))
        .collect()
}

fn is_require(call: &CallExpression) -> Option<String> {
    match &call.callee {
        Expression::Identifier(id) if id.name == "require" && call.arguments.len() == 1 => {
            match call.arguments[0].as_expression() {
                Some(Expression::StringLiteral(s)) => Some(jstr(s.value)),
                _ => None,
            }
        }
        _ => None,
    }
}

fn dyn_spec(e: &Expression) -> DynSpec {
    match e {
        Expression::StringLiteral(s) => DynSpec::Static(jstr(s.value)),
        Expression::TemplateLiteral(t) => {
            let prefix = t
                .quasis
                .first()
                .map(|q| q.value.raw.to_string())
                .unwrap_or_default();
            let suffix = t
                .quasis
                .last()
                .map(|q| q.value.raw.to_string())
                .unwrap_or_default();
            if t.expressions.is_empty() {
                DynSpec::Static(prefix)
            } else if prefix.is_empty() {
                DynSpec::Unknown
            } else {
                DynSpec::Prefix { prefix, suffix }
            }
        }
        _ => DynSpec::Unknown,
    }
}

impl<'a, 's> Visit<'a> for Collector<'s> {
    fn visit_import_expression(&mut self, it: &ImportExpression<'a>) {
        self.dynamic.push((dyn_spec(&it.source), it.span.start));
        walk::walk_import_expression(self, it);
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if let Some(target) = is_require(it) {
            self.cjs_requires.push((target, it.span.start));
        }
        if let Expression::StaticMemberExpression(m) = &it.callee
            && matches!(m.property.name.as_str(), "get" | "resolve" | "getOrThrow")
        {
            for a in &it.arguments {
                if let Some(Expression::Identifier(id)) = a.as_expression() {
                    self.dynamic_lookups.push(id.name.to_string());
                }
            }
        }
        if is_for_root_async(&it.callee) {
            self.orm_configs.extend(factory_values(&it.arguments));
        } else if is_orm_callee(&it.callee) {
            self.orm_configs.extend(config_values(&it.arguments));
        }
        walk::walk_call_expression(self, it);
    }

    fn visit_new_expression(&mut self, it: &NewExpression<'a>) {
        if is_orm_callee(&it.callee) {
            self.orm_configs.extend(config_values(&it.arguments));
        }
        walk::walk_new_expression(self, it);
    }

    fn visit_ts_import_type(&mut self, it: &TSImportType<'a>) {
        let name = it.qualifier.as_ref().map(|q| {
            let mut cur = q;
            loop {
                match cur {
                    TSImportTypeQualifier::Identifier(id) => break id.name.to_string(),
                    TSImportTypeQualifier::QualifiedName(qn) => cur = &qn.left,
                }
            }
        });
        self.type_imports.push((
            it.source.value.as_str().unwrap_or_default().to_string(),
            name,
            it.span.start,
        ));
        walk::walk_ts_import_type(self, it);
    }

    fn visit_static_member_expression(&mut self, it: &StaticMemberExpression<'a>) {
        if let Expression::Identifier(id) = &it.object
            && self.ns_locals.contains(id.name.as_str())
        {
            self.ns_members
                .push((id.name.to_string(), it.property.name.to_string()));
            return;
        }
        walk::walk_static_member_expression(self, it);
    }

    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        if self.ns_locals.contains(it.name.as_str()) {
            self.ns_escaped.insert(it.name.to_string());
        }
    }

    fn visit_export_specifier(&mut self, it: &ExportSpecifier<'a>) {
        self.export_list_spans.push(it.span);
        walk::walk_export_specifier(self, it);
    }

    fn visit_assignment_expression(&mut self, it: &AssignmentExpression<'a>) {
        if let AssignmentTarget::StaticMemberExpression(m) = &it.left {
            let obj = dotted(&m.object).unwrap_or_default();
            if obj == "module.exports" || obj == "exports" || obj == "module" {
                self.cjs_exports = true;
            }
        }
        walk::walk_assignment_expression(self, it);
    }
}

fn export_name_of(n: &ExportExportName) -> Option<String> {
    match n {
        ExportExportName::Name(n) => Some(n.name.to_string()),
        ExportExportName::Default(_) => Some("default".to_string()),
        ExportExportName::Null => None,
    }
}

/// Parses `source` (the text of `rel`, located at `path`) and returns owned facts.
pub fn parse_source(rel: &str, path: &Path, source: &str) -> FileFacts {
    let mut facts = FileFacts::new(rel);
    let source_type = SourceType::from_path(path).unwrap_or_else(|_| SourceType::tsx());
    let allocator = Allocator::default();
    let options = ParseOptions {
        build_module_record: true,
        ..Default::default()
    };
    let ret = Parser::new(&allocator, source, source_type)
        .with_options(options)
        .parse();
    facts.parse_errors = ret.diagnostics.iter().count();
    let lines = Lines::new(source);
    let program = &ret.program;

    // Classes (top level only).
    for stmt in &program.body {
        let (class, exported) = match stmt {
            Statement::ClassDeclaration(c) => (Some(c.as_ref()), false),
            Statement::ExportDeclaration(e) => match &e.declaration {
                Declaration::ClassDeclaration(c) => (Some(c.as_ref()), true),
                _ => (None, false),
            },
            _ => (None, false),
        };
        if let Some(c) = class {
            facts.classes.push(class_fact(c, exported, &lines));
        }
    }

    // Top-level string constants, so that `@Inject(CONFIG)` and `{ provide: CONFIG }` match.
    for stmt in &program.body {
        let decl = match stmt {
            Statement::VariableDeclaration(v) => Some(v.as_ref()),
            Statement::ExportDeclaration(e) => match &e.declaration {
                Declaration::VariableDeclaration(v) => Some(v.as_ref()),
                _ => None,
            },
            _ => None,
        };
        let Some(decl) = decl else { continue };
        for d in &decl.declarations {
            if let (Some(name), Some(init)) = (d.id.get_identifier_name(), &d.init)
                && let Some(text) = string_value(init)
            {
                facts.str_consts.push((name.to_string(), text));
            }
        }
    }

    // Module record: imports, exports, requested modules.
    let mut ns_locals = HashSet::new();
    // Every imported local is tracked for static member access and escapes,
    // so `leafNs.x` on a named import of a namespace re-export can be traced.
    if let Some(m) = &ret.module_record {
        for i in &m.import_entries {
            ns_locals.insert(i.local_name.name.to_string());
        }
    }

    let mut collector = Collector {
        ns_locals: ns_locals.clone(),
        dynamic: vec![],
        ns_members: vec![],
        ns_escaped: BTreeSet::new(),
        export_list_spans: vec![],
        cjs_requires: vec![],
        type_imports: vec![],
        cjs_exports: false,
        dynamic_lookups: vec![],
        orm_configs: vec![],
        _src: std::marker::PhantomData,
    };
    collector.visit_program(program);

    let mut specifiers: BTreeSet<String> = BTreeSet::new();
    let mut local_export_names: Vec<(String, Option<String>)> = Vec::new();
    if let Some(m) = &ret.module_record {
        for (k, _) in m.requested_modules.iter() {
            specifiers.insert(k.to_string());
        }
        for i in &m.import_entries {
            let name = match &i.import_name {
                ImportImportName::Name(n) => ImportName::Named(n.name.to_string()),
                ImportImportName::Default(_) => ImportName::Default,
                ImportImportName::NamespaceObject | ImportImportName::Source(_) => {
                    ImportName::Namespace
                }
            };
            let (line, col) = lines.pos(i.statement_span.start);
            facts.imports.push(ImportRec {
                from: i.module_request.name.to_string(),
                name,
                local: i.local_name.name.to_string(),
                type_only: i.is_type,
                line,
                col,
                end_line: lines.line(i.statement_span.end),
            });
        }
        for e in &m.local_export_entries {
            let Some(exported) = export_name_of(&e.export_name) else {
                continue;
            };
            let local = match &e.local_name {
                ExportLocalName::Name(n) | ExportLocalName::Default(n) => Some(n.name.to_string()),
                ExportLocalName::Null => None,
            };
            local_export_names.push((exported.clone(), local.clone()));
            let (line, col) = lines.pos(e.span.start);
            let suppressed = suppressed_before(source, &program.comments, e.statement_span.start);
            facts.exports.push(ExportRec {
                exported,
                kind: ExportKind::Local(local),
                type_only: e.is_type,
                suppressed,
                line,
                col,
                end_line: lines.line(e.statement_span.end),
            });
        }
        for e in m
            .indirect_export_entries
            .iter()
            .chain(m.star_export_entries.iter())
        {
            let from = match &e.module_request {
                Some(r) => r.name.to_string(),
                None => continue,
            };
            let (line, col) = lines.pos(e.span.start);
            let suppressed = suppressed_before(source, &program.comments, e.statement_span.start);
            match (&e.import_name, export_name_of(&e.export_name)) {
                (ExportImportName::Name(n), Some(exported)) => facts.exports.push(ExportRec {
                    exported,
                    kind: ExportKind::ReNamed {
                        from: from.clone(),
                        name: n.name.to_string(),
                    },
                    type_only: e.is_type,
                    suppressed,
                    line,
                    col,
                    end_line: lines.line(e.statement_span.end),
                }),
                (_, Some(exported)) => facts.exports.push(ExportRec {
                    exported,
                    kind: ExportKind::ReNamespace { from: from.clone() },
                    type_only: e.is_type,
                    suppressed,
                    line,
                    col,
                    end_line: lines.line(e.statement_span.end),
                }),
                (_, None) => facts.stars.push(from.clone()),
            }
            specifiers.insert(from);
        }
        facts.dynamic = collector
            .dynamic
            .iter()
            .map(|(spec, start)| {
                let (line, col) = lines.pos(*start);
                DynRec {
                    spec: spec.clone(),
                    line,
                    col,
                }
            })
            .collect();
    } else {
        facts.dynamic = collector
            .dynamic
            .iter()
            .map(|(spec, start)| {
                let (line, col) = lines.pos(*start);
                DynRec {
                    spec: spec.clone(),
                    line,
                    col,
                }
            })
            .collect();
    }
    for (spec, _) in &collector.dynamic {
        if let DynSpec::Static(s) = spec {
            specifiers.insert(s.clone());
        }
    }
    for (target, _) in &collector.cjs_requires {
        specifiers.insert(target.clone());
    }
    // `import('x').Name` in a type position acts like `import { Name } from 'x'`.
    for (from, name, start) in &collector.type_imports {
        specifiers.insert(from.clone());
        if let Some(name) = name {
            let (line, col) = lines.pos(*start);
            facts.imports.push(ImportRec {
                from: from.clone(),
                name: ImportName::Named(name.clone()),
                local: String::new(),
                type_only: true,
                line,
                col,
                end_line: line,
            });
        }
    }
    facts.cjs_requires = collector
        .cjs_requires
        .iter()
        .map(|(t, _)| t.clone())
        .collect();
    facts.cjs_requires.sort();
    facts.cjs_requires.dedup();
    facts.specifiers = specifiers.into_iter().collect();
    facts.ns_members = collector.ns_members.clone();
    facts.ns_escaped = collector.ns_escaped.iter().cloned().collect();
    facts.cjs_exports = collector.cjs_exports;
    facts.dynamic_lookups = collector.dynamic_lookups.clone();
    facts.dynamic_lookups.sort();
    facts.dynamic_lookups.dedup();
    facts.orm_configs = collector.orm_configs.clone();

    // Local reference counts from oxc_semantic. References inside export
    // lists do not count: `export { a }` is not a use of `a`.
    let sem = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    let scoping = sem.scoping();
    let mut root_by_name: HashMap<String, oxc_semantic::SymbolId> = HashMap::new();
    for sym in scoping.symbol_ids() {
        if scoping.symbol_scope_id(sym) == scoping.root_scope_id() {
            root_by_name.insert(scoping.symbol_name(sym).to_string(), sym);
        }
    }
    let in_export_list = |span: Span| {
        collector
            .export_list_spans
            .iter()
            .any(|s| s.start <= span.start && span.end <= s.end)
    };
    let nodes = sem.nodes();
    let mut counts: HashMap<String, usize> = HashMap::new();
    for (name, sym) in &root_by_name {
        let n = scoping
            .get_resolved_references(*sym)
            .filter(|r| {
                let span = nodes.get_node(r.node_id()).kind().span();
                !in_export_list(span)
            })
            .count();
        counts.insert(name.clone(), n);
    }
    facts.local_refs = counts;

    // Export list and class names also need the suppression check, and that is
    // done above. Local export names are kept for the graph's lookup.
    let _ = local_export_names;
    facts
}

/// Reads and parses a file. Read errors are recorded, not raised.
pub fn parse_file(rel: &str, path: &Path) -> FileFacts {
    match std::fs::read_to_string(path) {
        Ok(src) => parse_source(rel, path, &src),
        Err(e) => {
            let mut f = FileFacts::new(rel);
            f.read_error = Some(e.to_string());
            f
        }
    }
}
