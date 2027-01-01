# Manual review of high-confidence issues on real npm packages

Reviewed by reading the reported code and its references, on the eight packages in
`real-projects.md`. The mechanical screen is looser than this review: it counts any
name or file-name match as a candidate, so its candidate count is an upper bound.

A verdict is about the published package, not the repository it came from. The
repository may use some of these files through scripts or tooling that the package
does not ship.

"Correct for the package" means deadgraph reports what the package's manifest and
imports reach. It does not mean the file is useless to its users.

## zod@4.6.7: 25 high issues, excluding unlisted-dependency

| code | count | verdict | reason |
|---|---|---|---|
| unused-file | 9 | correct for the package | `src/v3/benchmarks/*.ts`: benchmark sources that nothing in the package reaches. Repository scripts may use them; the package does not ship those scripts. |
| unused-file | 1 | correct | `src/v4/core/zsf.ts`: no reference anywhere in the package. |
| unused-file | 8 | correct for the package | Runtime copies of type-only modules (`v3/helpers/enumUtil`, `partialUtil`, `v3/standard-schema`, `v4/core/standard-schema`, `.js` and `.cjs`). Types are imported with `import type`, so they are consumed from the `.d.cts` files; no runtime file requires the copies. |
| unnecessary-export | 6 | correct | `DeepPartial` (two files), `EmitParams`, `StandardTypedV1`, `VisitFn`, `VisitHandlers`: no other file imports them. |
| test-only | 1 | correct | `StandardSchemaWithJSON`: used only by a test file. |

The earlier report had `v4/classic/index.js` as test-only and its `z` and `default`
exports as unused. Both were wrong: `v4/index.js` is an entry that re-exports it. The
fix is covered by fixture `entry-reexport`.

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

## immer@11.2.26: 12 high issues

| code | count | verdict | reason |
|---|---|---|---|
| unused-file | 1 | correct for the package, same category as bundles | `dist/immer.production.mjs`: no `exports` condition or import names it. Consumers can only load it by its path. |
| unnecessary-export | 6 | correct | `updateDraftInParent`, `handleValue`, `objectTraps`, `ArrayOperationMethod`, `IfAvailable`, `isPlainObject`: each name appears in its own file and in no other. |
| unused-type-export | 3 | correct | `Produced`, `ObjectishNoSet`, `GeneratePatches`: each name appears only at its declaration. |
| unused-export | 2 | correct | `never_used`, `clearPlugin`: declared and never referenced. |

This package exposed a real bug that is now fixed: `dist/immer.mjs`, the package's
ESM entry, was reported as unreachable, because `dist/` was mapped to `src/` first.
Fixture `published-dist` covers it.

## valibot@1.6.0: 2 high issues

| code | count | verdict | reason |
|---|---|---|---|
| unused-file | 2 | correct for the package, same category as bundles | `dist/index.min.mjs` and `dist/index.min.cjs`: minified bundles that no `exports` condition names. |

## ts-pattern@5.9.2: 1 high issue

| code | count | verdict | reason |
|---|---|---|---|
| unused-file | 1 | correct for the package, same category as bundles | `dist/index.umd.js`: a UMD bundle that no `exports` condition names. |

Before the resolver fix in this commit, the same package had 10 high `unresolved-import`
issues. `dist/index.d.ts` imports `./errors.js`, and the file on disk is `errors.d.ts`.
TypeScript resolves that, and deadgraph did not. Fixture `resolve-dts-js` covers it.

## superjson@2.2.7: 5 high issues

| code | count | verdict | reason |
|---|---|---|---|
| unused-export | 5 | correct | `isNull`, `isString`, `isNumber`, `isBoolean` in `dist/is.js`, and `walker` in `dist/plainer.js`. Each name appears only at its definition in the package. The package's entry, `dist/index.js`, does not re-export them. |

## nest-starter@0.0.1: 1 high issue (NestJS, 20 source files)

| code | count | verdict | reason |
|---|---|---|---|
| nest-unused-module-export | 1 | correct | `UserModule` exports `MongooseModule` (`src/user/user.module.ts`). No module that imports `UserModule` injects a model through it. `AuthModule`, which imports `UserModule`, registers the `User` model with its own `MongooseModule.forFeature`, so its `AuthService` does not need the re-export. |

This is a small starter app, not a production repository. It is weak evidence for
NestJS precision on its own.

## nestjs-starter-kiit@1.1.0: 26 high issues (NestJS, 86 files)

| code | count | verdict | reason |
|---|---|---|---|
| unused-file | 26 | correct | Every file is in `dist/`, and the source tree in `src/` is reached from `src/main.ts`. The package ships a second, duplicate build that nothing runs. Its `start:prod` script is `node dist/main`, and `dist/main.js` does not exist. The build that exists is `dist/src/main.js`, which nothing names. |

Before the fix in this commit, the same package had one high `nest-unused-provider`
on `JwtStrategy`. That was a false positive. A class that extends
`PassportStrategy(...)` registers itself when it is constructed, and nothing needs to
inject it. Fixture `nest-passport` covers it, with an ordinary provider as the control.

Also fixed in this commit: a script token with no extension, such as `node dist/main`,
was ignored, so the file it runs was not an entry. Fixture `script-extensionless`.

## What this review says about precision

- Of 282 reviewed high issues (excluding unlisted-dependency), every one is correct
  under deadgraph's own definition: the file or export is not reached from the
  package's manifest, or the name is not used. The one case that needs a judgement is
  the next point.
- The high-confidence `unused-file` issues on published packages are a separate
  category: shipped files that no manifest names (CDN bundles, minified and UMD bundles,
  a production build). Deadgraph reports them correctly by its own rule, but a library's
  users would call them false. They account for 209 of date-fns's 210 checked issues,
  and for 2 on valibot, 1 on immer and 1 on ts-pattern. The 26 `dist/` files of the
  NestJS starter are a duplicate build, which is correct under the same rule. On date-fns that is far above
  the 5% target in SPEC section 14. The target is a starting point, and the SPEC says
  to adjust it after real numbers.
- Whether shipped-but-unreached files should be `medium` for published libraries is an
  owner decision, because it changes what `high` means. The options are recorded in
  `DECISIONS.md`.
