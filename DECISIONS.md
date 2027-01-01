# Decisions

## Phase 0: feasibility (report for the project owner)

Status: **stopped after Phase 0, as the SPEC requires.** Waiting for the owner
to confirm the scope and package name before Phase 1.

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
