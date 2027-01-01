# Manual review of high-confidence issues on real npm packages

Reviewed by reading the reported code and its references, on the packages in
`real-projects.md`. The mechanical screen is looser than this review: it counts any
name or file-name match as a candidate, so its candidate count is an upper bound.

A verdict is about the published package, not the repository it came from. The
repository may use some of these files through scripts or tooling that the package
does not ship.

## zod@4.6.7: 25 high issues, excluding unlisted-dependency

| code | count | verdict | reason |
|---|---|---|---|
| unused-file | 9 | correct for the package | `src/v3/benchmarks/*.ts` (including `index.ts`): benchmark sources that nothing in the package reaches. They are used by repository scripts, which the package does not ship. |
| unused-file | 1 | correct | `src/v4/core/zsf.ts`: no reference anywhere in the package. |
| unused-file | 8 | correct for the package | Runtime copies of type-only modules (`v3/helpers/enumUtil`, `partialUtil`, `v3/standard-schema`, `v4/core/standard-schema`, `.js` and `.cjs`). Types are imported with `import type`, so they are consumed from the `.d.cts` files; no runtime file requires the copies. |
| unnecessary-export | 6 | correct | `DeepPartial` (two files), `EmitParams`, `StandardTypedV1`, `VisitFn`, `VisitHandlers`: no other file imports them. |
| test-only | 1 | correct | `StandardSchemaWithJSON`: used only by a test file. |

Before the fix in this commit, `v4/classic/index.js` was reported as test-only and
`z` and `default` in it were reported as unused. Both were wrong: `v4/index.js` is
an entry, and it re-exports `./classic/index.js`. This is the bug that the
`entry-reexport` fixture covers.

## zod@4.6.7: unlisted-dependency (210, excluded from the screen)

Test files in the tarball import `vitest` and other development packages, which the
published `package.json` does not declare. On the package as published, these are
unlisted, as reported. On the repository, they are listed under `devDependencies`,
so they would not be reported. The result depends on what is analysed.

## date-fns@4.4.0: 210 high issues, excluding unlisted-dependency

| code | count | verdict | reason |
|---|---|---|---|
| unused-file | 209 | **false positives for a consumer-facing library** | Every one is a file shipped on purpose and reached by no import: browser bundles (`cdn.js`, `cdn.min.js`, `cdnPolyfill`), per-locale bundles, type shims (`types.js`), test helpers (`_lib/test.js`), and `docs/config.js`. The bundles are loaded by URL, which deadgraph cannot see. |
| unnecessary-export | 1 | correct | `Setter` in `parse/_lib/Setter.js`: used only in its own file. |
| unlisted-dependency | 1 | correct for the tarball | `@date-fns/docs`, imported by `docs/config.d.ts`, is not in the published `package.json`. |

With `ignore` globs for the CDN bundles, shims, test helpers and `docs/config.js`,
date-fns reports 2 issues, and both are in the table above. The ignore list is not a
default, because it is specific to this package.

## What this review says about precision

- On the 25 reviewed zod issues, every one is correct for the package as published,
  with the judgement calls stated above.
- On date-fns, the high-confidence `unused-file` issues are 209 false positives for the
  package's users. They are far above the 5% target in SPEC section 14. The target is a
  starting point, and the SPEC says to adjust it after real numbers. Whether shipped
  but unreached files should be `medium` for published libraries is an owner decision;
  it changes the meaning of `high`. The options are recorded in `DECISIONS.md`.
