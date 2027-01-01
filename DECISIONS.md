# Decisions

## Phase 0: feasibility (report for the project owner)

Status: the Phase 0 stop was superseded. The owner's goal asked for all of
SPEC Phases 0–8 to be implemented in order. Phases 1–8 are below. The open
questions in this section were answered by the goal or remain owner items in
the final status table.

### Toolchain and dependencies

| Item | Pinned | Why |
|---|---|---|
| Rust | 1.100.1 (`rust-toolchain.toml`) | Lowest version the tree accepts. Oxc 0.165.1 alone needs 1.99.0, but transitive `smallvec` 2.0.0 needs 1.100. |
| `oxc_parser`, `oxc_semantic`, `oxc_ast`, `oxc_allocator`, `oxc_span`, `oxc_ast_visit` | `=0.165.1` | Latest on crates.io. Exact pin, as the SPEC requires. |
| `oxc_resolver` | `=11.25.1` | Latest on crates.io. Separate version line, as the SPEC requires. |

API was read from the crate sources that `cargo` downloaded for these exact
versions. docs.rs was blocked by the session's network policy, so it was not
used.

### What the spike can do

`spike/` parses one file and reports:

- imports, with resolution through `oxc_resolver`
- exports and re-exports (from `ModuleRecord`)
- dynamic imports
- decorated classes, constructor parameter types, and `@Inject` tokens
- `providers` arrays in `@Module` decorators
- reference count for each top-level symbol

Verified on `spike/fixtures/nest-chain`. Everything above came out as expected.

### Limits found

- **`ParseOptions::build_module_record` must be on.** Otherwise the parser
  returns no import or export metadata, and nothing fails visibly.
- **`export class X` is `Statement::ExportDeclaration`** in this version, not
  `ExportNamedDeclaration`.
- **Package imports show `UNRESOLVED`** until `node_modules` exists.
- **Not built on macOS or Windows.** Only Linux x86_64 was built here. The
  SPEC requires a real macOS arm64 check in Phase 0, and this environment has
  no such machine.

### Comparison on `nest-chain`

| Tool (version) | `unused-file` | `unused-export` | Dead providers | Dependency chain | Notes |
|---|---|---|---|---|---|
| Knip 6.59.0 | loader.ts, old-sync.ts | formatLegacyDate | miss | miss | `--reporter compact` is one line per issue. |
| fallow 4.2.0 | loader.ts, old-sync.ts | formatLegacyDate | miss | miss | Exits 1 on the error gate. `compact` has no confidence or reason. |
| nestlens-cli 0.1.1 | - | - | miss | miss | Starts a web server that never exits. `insights` was empty. Its README claims unused-provider detection. Providers owned by a module count as used. |
| @darraghor/eslint-plugin-nestjs-typed 7.2.5 (`injectable-should-be-provided`) | - | - | miss | miss | Passes the fixture. It does catch an `@Injectable` with no module registration. |
| nestjs-module-lint 0.11.0 | - | - | out of scope | out of scope | Checks unused module imports, not providers. The npm package needs a `postinstall` binary download, which the SPEC forbids. Under `--ignore-scripts` the binary is missing. |

Result: the four NestJS tools do not find the provider chain. Knip and fallow
find the file and export issues only. This supports the SPEC's central
claim. No existing tool in this comparison solves the gap.

Note: `eslint-plugin-nestjs-typed` does not exist on npm under that name. The
maintained package is `@darraghor/eslint-plugin-nestjs-typed`.

### Token measurement (from the SPEC's Giai đoạn 0 table)

Measured on a synthetic project with 50 planted issues, with
`gpt-tokenizer` 4.1.2. These are estimates. Different models tokenize
differently.

| Output | Bytes | Tokens |
|---|---|---|
| fallow `dead-code --format json` | 32.642 | 8.342 |
| Knip `--reporter json` | 10.530 | 2.773 |
| Knip `--reporter symbols` | 1.851 | 735 |
| fallow `--format compact` | 1.847 | 703 |
| Draft `agent` format (hand-written) | 1.016 | 473 |
| Knip `--reporter compact` | 1.067 | 441 |

The draft `agent` format is not yet implemented. It is a hand-written
example, and its size is not proof of savings. Knip `compact` is about as
small, so deadgraph cannot claim a saving on size alone.

The fallow MCP server defines 15 tools. Loaded in full, they cost about 5.851
tokens, which is why the SPEC prefers the CLI over MCP for v1.

### Open questions for the owner

1. Name and npm scope. `@<scope>` is still a placeholder.
2. Scope: every JS/TS project, as the latest direction says, or NestJS first?
3. Knip `compact` and fallow `compact` are already cheap for agents. Is a
   separate format still worth building, or should the effort go into the
   dependency-chain analysis, which no tool has?
4. Approve continuing to Phase 1 after this review.

## Phase 1 decisions (core library, CLI, fixture harness)

- **Fixture expectation corrected.** Phase 0 said `old-sync.ts` is medium. That contradicted SPEC sections 8 and 9, because the dynamic import that would lower confidence lives in a dead file. The fixture now has a live file with an unresolvable import (`plugins/registry.ts`) and a dead neighbour (`plugins/legacy.ts`), which is the medium case. Details: `fixtures/nest-chain/EXPECTED.md`.
- **Pinned toolchain.** Rust 1.100.1. `smallvec 2.0.0` needs 1.100, even though Oxc alone needs 1.99.
- **`with_build_nodes(true)` on the semantic builder.** Without it, `AstNodes::get_node` panics when the reference list is read. Found by the fixture run.
- **Oxc string values.** `JSStr::as_str()` returns `None` for lone surrogates, so the adapter falls back to `display()`. Property names use the same rule.
- **Dynamic imports.** A fixed prefix keeps every matching file alive. A fully computed name sets a flag that lowers confidence for dead-code reports in that folder, only when the importing file is alive.
- **Entries.** Package `main`, `module`, `types`, `bin`, `exports`, script paths, conventional names (`src/main`, `src/index`, `src/server`, `src/app`, `index`), root tool config files, and `entry` from config. A test file is never a production entry.
- **Dead importers still count.** A dependency used by a dead file is still counted as used. This is conservative: it avoids false "unused dependency" reports, at the cost of missing some real ones.
- **`unused-file` is reported at file level only.** Dead files do not also get per-export issues.
- **`.d.ts` files are not reported.** They are treated as declarations, not code.
- **Exports of entry and test files are not reported.** Files with CJS writes or syntax errors are also skipped for export checks, because their facts are partial.
- **`test-only` applies only to non-test files** reached only from test entries.
- **`require` targets count as fully used.** CJS consumers are not traced by name.
- **Known binaries.** Script binaries are mapped to packages with a table (`KNOWN_BINS`) when `node_modules` is missing. This covers common tools, not all of them. Without `node_modules`, a `medium` confidence is set and the tag `no-node-modules` is added.
- **Config name** is `deadgraph.json` in the project root.
- **No attribution trailer.** Commit messages contain no model name, following the goal rule.

## Phase 1 status

- Done: workspace, core library, CLI (`--format text|json|github`, `--config`, `--production`, `--no-production`, `--min-confidence`, `--threads`, `--exit-zero`), fixture harness with exact two-way comparison, CI workflow.
- Not done: `explain`, `--format agent`, baseline, `init`, monorepo fixtures, NestJS analysis, npm packaging, benchmarks.
- Not verified: macOS and Windows. The CI matrix includes them, but they have not run.

## Phase 2: file graph and import resolution

- **Static `import()` makes its target fully used.** A literal dynamic import keeps the target alive. Its name is not traced.
- **Prefix dynamic import keeps matching files alive.** A template or concatenated prefix keeps every file under that prefix. Those files are not reported as unused.
- **`.d.ts` files are not reported** (see Phase 1).
- **Resolution** uses `oxc_resolver` with tsconfig `paths`, `extends` chains (including from installed packages), wildcard and conditional `exports`, and workspace packages resolved to their source.
- **Unresolved imports** are reported as `unresolved-import`.

## Phase 3: symbol graph and export analysis

- **`export * as ns` is traced per member.** Each member used through the namespace counts; unused members are reported.
- **Barrels**: re-exports are followed to the defining file. A re-export that nothing uses is reported at the barrel.
- **CJS**: `module.exports` and `exports.x =` writes make the file's exports partially known. Consumers that use `require` keep the whole target used; their names are not traced.
- **Files with CJS writes or syntax errors** skip export checks, because their facts are partial. A warning names the file when the problem is a syntax error.
- **`unnecessary-export`** is reported for an export used only in its own file.
- **`unused-type-export`** covers exported types and interfaces.
- **Entry and test files** have their exports exempt.
- **All exports, `bin` and `main` targets** are entries.
- **`test-only`** is reported only for non-test files reached only from test entries.

## Phase 4: dependencies and monorepos

- **Workspace imports count as use** of the workspace package, not as unlisted dependencies.
- **Dependency used only by a dead file still counts as used.** This is conservative (see Phase 1).
- **`ignoreDependencies`** marks a package as used. A name that matches no dependency produces a warning (see the stale-ignore warning in Phase 8).
- **Without `node_modules`**, script binaries are mapped to packages with the `KNOWN_BINS` table, and confidence is medium with the tag `no-node-modules`. The table covers common tools only.
- **`.prettierrc.json` and similar configs** are read per package, so each workspace uses its own.
- **`outDir` and `rootDir`** are taken relative to the package directory. This is an assumption; a monorepo with an unusual layout may need an `entry` in config.

## Phase 5: agent interface

- **Format** is `deadgraph/1`: a header with counts, then groups by `code confidence [tag]`. File lines are `range symbol [< related]`, joined by ` ;`. `warnings=N` and, when cut, `more=N next: --after <key>` follow.
- **Token estimate** is bytes / 2, rounded up. The default budget is 2000, and `--summary` is 200. The estimate is conservative on the benchmark inputs (see `bench/results/tokens.md`), so the budget leaves room.
- **Escaping**: file and symbol names are escaped (newline, control characters) so a name cannot forge a line. Tested with a hostile file name.
- **Determinism**: output is byte-identical across thread counts. A golden file covers it.
- **Paging** re-joins to the full report (tested at issue level).
- **`--help` and `explain` stay under 600 tokens**, checked by test.
- **`init --agent`** prints a snippet of under 150 tokens and writes nothing.

## Phase 6: NestJS

Liveness of providers is computed from facts, not from registration alone (SPEC section 9).

- **Identities**: class `c|<file>|<Name>`, token constant `t|<file>|<NAME>`, string constant `s|<text>`, package import `x|<pkg>|<name>`.
- **Roots**: lifecycle hooks; class or member decorators that are not neutral (neutral = `Injectable`, `Module`, `Global`); `APP_GUARD`, `APP_INTERCEPTOR`, `APP_PIPE`, `APP_FILTER` from `@nestjs/core`, judged by the resolved name so aliases count; runtime lookups `get`, `resolve`, `getOrThrow` with an identifier argument; `@UseGuards`, `@UseInterceptors`, `@UsePipes`, `@UseFilters` arguments.
- **Fixpoint**: needed identities and live classes are computed together. Loose-name matching is used only when an exact identity is not found.
- **Confidence** drops to medium when any injection is unknown or matched by loose name. Such issues are not high-confidence claims.
- **Dynamic modules** (`forRoot`, `forFeature`, a provider list that is not static) are skipped with a warning naming `DynamicModule`.
- **`nest-unused-module-export`** is skipped for `@Global` modules and for library packages (private is false and `main` or `exports` is set). Consumers exclude the module's own registrations.
- **`NEST_IMPLICIT`** in `deps.rs` lists packages that NestJS uses without an import (`reflect-metadata`, `class-validator`, `class-transformer`, `@nestjs/platform-express`). They count as used, and each has a reason in `deps.rs`.
- **TypeORM, Prisma, and Drizzle**: see the Phase 6 addendum below.

## Phase 7: npm packaging (Linux x64 only)

- **Shape**: a main package with a launcher and no dependencies, and one platform package per target, with `os` and `cpu` set. Platform packages are pinned as `optionalDependencies`. There is no `postinstall`.
- **Binary**: static musl, stripped, LTO. About 4.8 MB.
- **Placeholders**: package name `deadgraph`, platform package `deadgraph-linux-x64` without a scope. The real name and `@<scope>` are owner items.
- **Only `linux-x64` is built.** `packaging/platforms.json` lists the others as pending: `linux-arm64`, `darwin-x64`, `darwin-arm64`, `win32-x64`, `win32-arm64`.
- **Not published.** The tarballs are built and installed from disk by `packaging/test/install-test.sh`. No npm publish was run.
- **CI** (`.github/workflows/package.yml`) runs the same steps on ubuntu only. It has not been run on GitHub from here.

## Phase 8: docs, annotations, init, benchmarks

- **`deadgraph init`** writes `deadgraph.json` from the analysis. It includes the entries found, the NestJS rule when it applies, and comments. It refuses to overwrite without `--force`. With no entry found, the entry list is empty and a comment says what to add.
- **Config schema** is `schemas/deadgraph.schema.json`. It is copied into the main package as `schema.json`, so the `$schema` path that `init` writes resolves after install.
- **Stale ignore entries** (an `ignore` or `ignoreExports` glob, or an `ignoreDependencies` name, that matches nothing) produce a warning. This closes the SPEC 10 requirement.
- **GitHub annotations** are one per issue: `::error|::warning file=…,line=…,col=…,title=deadgraph::CODE symbol: reason`.
- **Benchmarks** are in `bench/`, with pinned Knip 6.59.0 and gpt-tokenizer 4.1.2. Results are in `bench/results/`. Token cost per item is 0.95–1.14 of Knip's on the inputs measured. Speed: deadgraph is faster at 200 and 2,000 files, and Knip is faster at 10,000 (482 ms against 736 ms). Numbers are from this container, not a dedicated machine.
- **Task-level benchmark** (SPEC section 11) has **not been run**. It needs pinned real repositories, an agent, and repeated runs. No result is reported.

## Phase 6 addendum: TypeORM-style loaders (SPEC section 9)

- **Fixed globs are read** from `entities`, `migrations` and `subscribers` in the object given to `new DataSource({...})` and `TypeOrmModule.forRoot({...})`. A string in the array is a glob, relative to the project root, with a leading `./` removed. The files it matches are production entries, so they are not reported.
- **Read since the fix in this addendum**: `forRootAsync` when `useFactory` returns an object literal directly (see the `orm-async` fixture). **Not read**: a factory that builds the object indirectly, computed globs such as `__dirname + '/...'`, and a list held in a variable. Classes in the list are ordinary imports and are tracked as such.
- **Convention names**: `*.entity.*`, `*.migration.*`, `*.subscriber.*`, `prisma/seed.*`, and `schema.*` inside a `drizzle` folder. The SPEC gives the first three names and says Prisma seed and Drizzle schema files follow the same rule. It does not say which file names those are, so the choice above is a guess, and it is easy to change in `src/orm.rs`.
- **Confidence**: an unused convention file is `low` and is tagged `orm-convention`. It is low whether or not a glob was read, because a glob that matches a file loads it, and a file that no glob matches has an untraced loader. This wins over the dynamic-import medium.
- **Fixture correction** (`fixtures/orm-typeorm`): the first version of `expected.json` listed `data-source.ts` and `db.module.ts` as entries. Both are imported by `index.ts`, so they are not entries. The expectation was corrected, before any commit of this fixture, and the reason is recorded in its `_note`.
- **Mutation checks**: removing glob reading fails `orm-typeorm` on the three glob-loaded entity and migration files. Removing `forRoot` recognition fails it on `models/account.entity.ts`. The originals were restored and the suite passes.

## Phase 8 addendum: `--workspace` and `--timings` (SPEC section 10)

- **`--workspace`** takes a package name or a folder. The root package is not a workspace, so it cannot be selected. An unknown name is a usage error (exit 2) that lists the workspaces. The filter keeps issues whose file is inside the folder, and it runs before the exit code is computed, like every other filter.
- **`--timings`** prints each step's wall-clock time to stderr. The library returns the times in `Analysis::timings`; the CLI prints them. Stdout is unchanged.
- **Help text** must stay under 600 tokens (SPEC section 10). The test measures bytes / 2, and `--help` is 1199 bytes to fit. Descriptions were shortened to make room.

## Phase 8 addendum: hardening, schema and docs (SPEC 14 and 17)

- **Unknown issue codes are errors.** A misspelled code in `rules`, or in a workspace override, used to be ignored without a word. It is now exit 2 and names the key. The schema lists the codes as the only allowed rule keys, and a test checks the list against `Code::ALL`.
- **Robustness** (`crates/deadgraph/tests/robustness.rs`): each `.ts` file in `nest-live` is cut at several points and replaced with random bytes, the config and manifests are replaced with malformed text, and a project is filled with random sources. The accepted exit codes are 0, 1 and 2. No panic text, no hang over 60 seconds. The generator has a fixed seed. This does not prove absence of crashes; it is a fixed set of cases.
- **Schema check** (`bench/check-schema.js`, ajv 8.17.1 pinned): `init` output validates in strict mode, and the schema rejects an unknown key, a bad severity, an unknown code, a bad framework value, a bad confidence and a string entry list.
- **Precision and speed targets (SPEC 14)** are not verified on real repositories. The speed was measured on synthetic projects; 10,000 files took 736 ms here, under the 2-second target, on a container and not a laptop.
- **Docs (SPEC 17)** are in `docs/`: config, issue codes, CI and baselines, agents, known limits. Each command and output in them was run against the binary. `CONTRIBUTING.md` was added.

## Known gaps (not done, and not claimed)

- Windows and macOS: not built and not tested here. CI lists them but has not been seen.
- Platforms other than linux-x64: not built.
- TypeORM loaders in a `forRootAsync` factory that builds its object indirectly, and computed globs. Prisma and Drizzle are convention-only.
- Symbol-level `<` chains in the agent output. Only file-level chains are shown, plus NestJS `related`.
- Nest issues with an unknown injection are medium, not high.
- The first commit `21e8910` has a model-name co-author trailer, which the goal forbids. Fixing it needs a history rewrite and force push, so it is an owner decision. Later commits have none.
- Mutation checks for NestJS were run by hand, not kept as tests.
- Real-repository benchmarks (at least five pinned OSS repos, two NestJS) were not run.

## Phase 8 addendum: real npm packages (SPEC 14)

- **Method.** `bench/real-projects.js` downloads eight pinned npm packages, runs deadgraph on them, and screens each high-confidence issue for a reference elsewhere in the package. The screen is an upper bound. The verdicts were made by reading the code, in `bench/results/real-projects-review.md`.
- **Scope.** Six general packages (zod, date-fns, immer, valibot, ts-pattern, superjson) and two NestJS starter apps (`nest-starter@0.0.1`, 20 files; `nestjs-starter-kiit@1.1.0`, 86 files). The starters are the only NestJS packages on the registry that ship `.ts` source, and they are small. They are not production repositories, so they are weak evidence for NestJS precision. SPEC 14 asks for at least two NestJS repositories and about five repositories in all. GitHub access is limited to `deadgraph/deadgraph`, so no other repository was read. The count is met with npm packages, not with open-source repositories.
- **Result.** 282 high issues were reviewed, excluding unlisted-dependency. All are correct under deadgraph's own definition: not reached from the manifest, or not used. The high-confidence `unused-file` issues on published packages are a separate category: shipped files that no manifest names (CDN bundles, minified and UMD bundles, a production build). They are 209 of the 210 date-fns issues. For a library's users these are false positives, and they are far above the 5% precision target in SPEC 14. Whether such files should be `medium` for published libraries is an owner decision, because it changes what `high` means. Until then, `docs/limits.md` tells users to add them to `ignore`.
- **Fix: `.js`, `.cjs` and `.mjs` specifiers fall back to their declaration files.** TypeScript resolves `./errors.js` to `errors.d.ts` when there is no `errors.js`. The runtime file must come first: with `.d.ts` first, a `foo.js` that ships beside `foo.d.ts` was reported unused, which was a regression of 968 files on date-fns. Fixture `resolve-dts-js`, with `codes` set so that it fails on `unused-file`.
- **Fix: a file named by the manifest is an entry.** `dist/immer.mjs`, the ESM entry of immer, was reported unreachable, because `dist/` was mapped to `src/` first and the mapping won. The literal file is now an entry, and the source mapping is kept as well. Fixture `published-dist`.
- **Fix: a script path with no extension is an entry.** Script tokens were kept only when they had a source extension, so `node dist/main`, the NestJS template's start script, did not make `dist/main.js` an entry. Any token with a `/` is now tried, and `map_output` keeps only the paths that exist. Fixture `script-extensionless`.
- **Fix: a class that extends `PassportStrategy(...)` is a root.** The strategy registers itself when it is constructed, and nothing injects it, so `nest-unused-provider` was a false positive on `JwtStrategy`. The base name is matched by its local identifier, so an aliased import is not recognised. Fixture `nest-passport`, with an ordinary provider as the control.
- **Fix: entries re-export as public API.** Exports of an entry, and anything it re-exports with `export *` or `export { x } from`, were reported unused when the chain was not reached through an import. Fixture `entry-reexport`.
- **Fix: declaration merging.** An interface and a namespace with one name gave two issues. The name is now reported once. Fixture `declaration-merge`.
- **Fix: `.ts` to `.d.ts`.** Fixture `resolve-dts`.
- **Each fix is mutation-checked:** with the change removed, its fixture fails.

## Phase 8 addendum: forRootAsync (SPEC 9, TypeORM)

- **Read when the factory returns an object literal.** `TypeOrmModule.forRootAsync({ useFactory })` is read for the object its factory returns: an arrow with an expression body, a function or arrow with a block body, or the method form `useFactory() { return {...} }`. The fixed globs in that object are loaded as entries, as in `forRoot`. The object is returned as an owned value from the adapter, so no AST lifetime leaves it.
- **Not read**: a factory that builds the object in a variable or calls a helper. Its globs are unknown, so the files it might load are not marked. Files that match an ORM convention stay low confidence, and `docs/limits.md` says so.
- **Found while writing the fixture**: the method form `useFactory() {}` is an `ObjectPropertyKind::MethodProperty`, not an `ObjectProperty`. The first version missed it, and the fixture caught that.
- **Fixture `orm-async`** has `deadgraph.json` with `minConfidence: low`, so the convention file is visible. Without it the low issue is hidden and the fixture says so. Mutation-checked: without the factory reading, the fixture fails.

## Phase 7 and 8 addendum: determinism and dependency checks (SPEC 14)

- **Determinism** (`crates/deadgraph/tests/determinism.rs`): for four fixture projects and four formats (text, json, github, agent), stdout with one thread and with eight threads is byte-identical, and a second eight-thread run matches the first. The test checks that output is not empty, so it cannot pass by printing nothing.
- **Dependency checks** (`deny.toml`, run with cargo-deny 0.22.3 here): `licenses`, `advisories`, `bans` and `sources` pass. `bans` shows duplicate versions of `smallvec`, `syn`, `windows-link`, `windows-sys` and `hashbrown` as warnings. They come from the dependency tree and are not errors.
- **License allow list**: MIT, Apache-2.0 (with and without the LLVM exception), Unicode-3.0 and Unlicense, plus Zlib. These are the licenses the tree uses. Only the licenses the tree uses are allowed, so a new dependency with another license fails the check. The project's own license is still unconfirmed (MIT by default).
- **CI**: a `deny` job in `.github/workflows/ci.yml` runs `cargo deny check` through `EmbarkStudios/cargo-deny-action@v2`. The job has not run on GitHub. The commands were run locally.

## Owner decisions (recorded)

- **Extra real repositories (SPEC 14): yes, pending names.** Add one or two public NestJS repositories with source, read-only, to run the real-repository check. Until then, the two NestJS starters are the only NestJS evidence, and they are small.
- **CI on macOS and Windows: yes, owner to check.** The `test` matrix in `.github/workflows/ci.yml` covers them. Their results are not in this repository's history yet. Until the owner reports them, macOS and Windows are not verified.
- **SPEC 11 task-level benchmark: out of scope for this goal.** It needs one agent run per tool on pinned repositories, with Knip and fallow, and a total token count. It is recorded as not done, and it is a separate piece of work.
- **Rewriting `develop` to remove the four model-name trailers: no.** Commits `21e8910`, `497b7fa`, `e782d95` and `58b0ec1` keep their trailers. Later commits do not have them. A force-push to a shared branch is not done here.
