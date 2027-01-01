# Configuration reference

deadgraph reads `deadgraph.json` from the project root. Use `--config <file>` to
read another file. The file is JSON with comments. Run `deadgraph init` to write
a starting file. Its `$schema` points at `schema.json` in the npm package, so
editors can complete the keys. The schema source is `schemas/deadgraph.schema.json`.

A file with an unknown key, a misspelled issue code or a bad value stops the run
with exit code 2 and a one-line message. Nothing is ignored silently.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `entry` | string[] | `[]` | Extra entry files, as globs relative to the project root. Added to the entries that are found automatically. |
| `project` | string[] | every JS/TS file | Globs of files to analyse. |
| `ignore` | string[] | `[]` | Globs of files that are analysed but never reported. |
| `ignoreDependencies` | string[] | `[]` | Package names never reported as unused or unlisted. |
| `ignoreExports` | object | `{}` | Maps a file glob to export names that are never reported. |
| `rules` | object | `{}` | Severity per issue code: `"error"`, `"warn"` or `"off"`. See [issues](issues.md). |
| `frameworks` | object | `{"nestjs": "auto"}` | `"auto"` turns a framework on when its package is in `package.json`. `true` or `false` forces it. |
| `minConfidence` | string | `"medium"` | Hide issues below this level: `"high"`, `"medium"` or `"low"`. |
| `production` | boolean | `false` | Ignore test files, and code that only tests use. |
| `autoEntries` | boolean | `true` | Find entries from `package.json` and conventional names such as `src/index.ts`. |
| `workspaces` | object | `{}` | Per-workspace overrides. The key is a package name or a folder. Only `rules` is read from an override. |

## Examples

Turn two rules on or off, and hide a tool that is loaded by name:

```json
{
  "entry": ["scripts/seed.ts"],
  "rules": { "unused-export": "warn", "test-only": "off" },
  "ignore": ["src/generated/**"],
  "ignoreDependencies": ["@types/ms"]
}
```

A monorepo where one package is looser:

```json
{
  "workspaces": {
    "packages/legacy": { "rules": { "unused-file": "warn" } }
  }
}
```

## Default severity

| Issue | Default |
|---|---|
| `unnecessary-export`, `test-only` | `warn` |
| All other codes | `error` |

A `warn` issue does not change the exit code. An `error` issue does.

## Comments

The comment directly above an export can mark it as intended:

```ts
/** @public part of the library API */
export function parse() {}
```

`// deadgraph-ignore` in the same place has the same effect. Both apply to
exports only. To ignore a whole file, use `ignore`.

## Ignore entries that match nothing

An `ignore` or `ignoreExports` glob, or an `ignoreDependencies` name, that
matches no file or package produces a warning. Remove stale entries.
