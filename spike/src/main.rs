//! Phase 0 feasibility spike: parse one TS/JS file with Oxc and extract what
//! the SPEC needs (imports, exports, decorators, constructor parameter types,
//! @Module providers arrays, per-symbol reference counts).
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;

fn type_name_of(ty: &TSType) -> Option<String> {
    match ty {
        TSType::TSTypeReference(r) => match &r.type_name {
            TSTypeName::IdentifierReference(id) => Some(id.name.to_string()),
            TSTypeName::QualifiedName(q) => Some(format!("{}", q.right.name)),
            _ => None,
        },
        _ => None,
    }
}

fn decorator_name(d: &Decorator) -> String {
    match &d.expression {
        Expression::CallExpression(c) => match &c.callee {
            Expression::Identifier(id) => format!("@{}(...)", id.name),
            _ => "@?(...)".into(),
        },
        Expression::Identifier(id) => format!("@{}", id.name),
        _ => "@?".into(),
    }
}

fn inject_token(p: &FormalParameter) -> Option<String> {
    p.decorators.iter().find_map(|d| match &d.expression {
        Expression::CallExpression(c) if matches!(&c.callee, Expression::Identifier(i) if i.name == "Inject") => {
            c.arguments.first().and_then(|a| a.as_expression()).map(|e| match e {
                Expression::Identifier(i) => i.name.to_string(),
                _ => "<expr>".into(),
            })
        }
        _ => None,
    })
}

fn providers_of(class: &Class) -> Vec<String> {
    let mut out = vec![];
    for d in &class.decorators {
        let Expression::CallExpression(c) = &d.expression else {
            continue;
        };
        let Some(Argument::ObjectExpression(_)) = c.arguments.first() else {
            continue;
        };
        let Some(Expression::ObjectExpression(obj)) =
            c.arguments.first().and_then(|a| a.as_expression())
        else {
            continue;
        };
        for prop in &obj.properties {
            let ObjectPropertyKind::ObjectProperty(p) = prop else {
                continue;
            };
            if !p
                .key
                .static_name()
                .is_some_and(|n| n.as_str() == Some("providers"))
            {
                continue;
            }
            if let Expression::ArrayExpression(arr) = &p.value {
                for el in &arr.elements {
                    match el.as_expression() {
                        Some(Expression::Identifier(i)) => out.push(i.name.to_string()),
                        _ => out.push("<dynamic>".into()),
                    }
                }
            }
        }
    }
    out
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: deadgraph-spike <file>");
    let source = std::fs::read_to_string(&path).expect("read file");
    let allocator = Allocator::default();
    let source_type = SourceType::from_path(&path).unwrap_or_default();
    let options = oxc_parser::ParseOptions {
        build_module_record: true,
        ..Default::default()
    };
    let ret = Parser::new(&allocator, &source, source_type)
        .with_options(options)
        .parse();
    for e in ret.diagnostics.iter() {
        println!("parse-error: {e}");
    }
    let program = &ret.program;

    println!("## module record");
    if let Some(m) = &ret.module_record {
        let resolver = oxc_resolver::Resolver::new(oxc_resolver::ResolveOptions {
            extensions: vec![
                ".ts".into(),
                ".tsx".into(),
                ".js".into(),
                ".jsx".into(),
                ".mjs".into(),
                ".cjs".into(),
            ],
            extension_alias: vec![(".js".into(), vec![".ts".into(), ".js".into()])],
            ..Default::default()
        });
        let dir = std::path::Path::new(&path)
            .parent()
            .unwrap_or(std::path::Path::new("."));
        let dir = std::fs::canonicalize(dir).unwrap_or(dir.to_path_buf());
        for i in &m.import_entries {
            let spec = i.module_request.name.as_str();
            let target = match resolver.resolve(&dir, spec) {
                Ok(res) => format!("{}", res.path().display()),
                Err(_) => "UNRESOLVED".into(),
            };
            println!(
                "import from={spec} imported={:?} local={} -> {target}",
                i.import_name, i.local_name.name
            );
        }
        for e in &m.local_export_entries {
            println!(
                "export local={:?} exported={:?}",
                e.local_name, e.export_name
            );
        }
        for e in &m.indirect_export_entries {
            println!(
                "reexport from={:?} exported={:?}",
                e.module_request.as_ref().map(|r| r.name.to_string()),
                e.export_name
            );
        }
        println!("dynamic-imports={}", m.dynamic_imports.len());
    }

    println!("## classes");
    for stmt in &program.body {
        let class = match stmt {
            Statement::ClassDeclaration(c) => Some(c.as_ref()),
            Statement::ExportDeclaration(e) => match &e.declaration {
                Declaration::ClassDeclaration(c) => Some(c.as_ref()),
                _ => None,
            },
            _ => None,
        };
        let Some(class) = class else { continue };
        let name = class
            .id
            .as_ref()
            .map(|i| i.name.to_string())
            .unwrap_or_default();
        let decs: Vec<String> = class.decorators.iter().map(decorator_name).collect();
        println!("class {name} decorators=[{}]", decs.join(" "));
        for el in &class.body.body {
            if let ClassElement::MethodDefinition(m) = el
                && m.kind == MethodDefinitionKind::Constructor
            {
                for p in &m.value.params.items {
                    let ty = p
                        .type_annotation
                        .as_deref()
                        .and_then(|t| type_name_of(&t.type_annotation));
                    println!("  ctor-param type={:?} inject={:?}", ty, inject_token(p));
                }
            }
        }
        let providers = providers_of(class);
        if !providers.is_empty() {
            println!("  module providers=[{}]", providers.join(", "));
        }
    }

    println!("## symbol references (top-level)");
    let sem = SemanticBuilder::new()
        .with_check_syntax_error(false)
        .build(program)
        .semantic;
    let scoping = sem.scoping();
    for sym in scoping.symbol_ids() {
        if scoping.symbol_scope_id(sym) != scoping.root_scope_id() {
            continue;
        }
        let refs = scoping.get_resolved_reference_ids(sym).len();
        println!("symbol {} refs={}", scoping.symbol_name(sym), refs);
    }
}
