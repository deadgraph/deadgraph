//! TypeORM-style loaders (SPEC section 9). ORM setups often load entities,
//! migrations and subscribers by glob. A fixed glob string in the setup names the
//! files that are loaded, so they are entries. A file that matches a naming
//! convention and is still unused is low confidence, because its loader is not
//! traced.

use crate::facts::Val;

/// Keys of an ORM setup that list files to load.
const LOADER_KEYS: [&str; 3] = ["entities", "migrations", "subscribers"];

/// Glob strings that a setup object names as fixed string constants. Classes and
/// other identifiers are not globs, and they are tracked as imports instead.
/// Anything computed (`__dirname + '/...'`, a function call) is not read.
pub fn fixed_globs(setup: &Val) -> Vec<String> {
    let Val::Object(props) = setup else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (key, value) in props {
        if !LOADER_KEYS.contains(&key.as_str()) {
            continue;
        }
        if let Val::Array(items) = value {
            for item in items {
                if let Val::Str(glob) = item {
                    out.push(glob.trim_start_matches("./").to_string());
                }
            }
        }
    }
    out
}

/// Files that an ORM naming convention marks: `*.entity.*`, `*.migration.*`,
/// `*.subscriber.*`, `prisma/seed.*`, and `schema.*` inside a `drizzle` folder.
pub fn is_convention(rel: &str) -> bool {
    let parts: Vec<&str> = rel.split('/').collect();
    let name = parts.last().copied().unwrap_or(rel);
    if [".entity.", ".migration.", ".subscriber."]
        .iter()
        .any(|k| name.contains(k))
    {
        return true;
    }
    let folders = &parts[..parts.len() - 1];
    (folders.last() == Some(&"prisma") && name.starts_with("seed."))
        || (folders.contains(&"drizzle") && name.starts_with("schema."))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(props: Vec<(&str, Val)>) -> Val {
        Val::Object(props.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    #[test]
    fn reads_only_fixed_strings_in_loader_keys() {
        let setup = obj(vec![
            ("type", Val::Str("postgres".into())),
            (
                "entities",
                Val::Array(vec![
                    Val::Str("./src/**/*.entity.ts".into()),
                    Val::Ident("User".into()),
                    Val::Other,
                ]),
            ),
            (
                "migrations",
                Val::Array(vec![Val::Str("src/migrations/*.ts".into())]),
            ),
            ("synchronize", Val::Str("src/x.ts".into())),
            ("subscribers", Val::Other),
        ]);
        assert_eq!(
            fixed_globs(&setup),
            vec!["src/**/*.entity.ts", "src/migrations/*.ts"]
        );
        assert!(fixed_globs(&Val::Other).is_empty());
    }

    #[test]
    fn marks_orm_conventions_only() {
        assert!(is_convention("src/user.entity.ts"));
        assert!(is_convention("src/db/1700-init.migration.ts"));
        assert!(is_convention("src/audit.subscriber.js"));
        assert!(is_convention("prisma/seed.ts"));
        assert!(is_convention("db/drizzle/schema.ts"));
        assert!(!is_convention("src/entity.ts"));
        assert!(!is_convention("src/seed.ts"));
        assert!(!is_convention("src/drizzle/query.ts"));
        assert!(!is_convention("src/user.service.ts"));
    }
}
