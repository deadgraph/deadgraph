# Packaging

How the npm packages are built and tested. Publishing is not part of this folder.

## Layout

- `platforms.json`: the platforms that have a build. Only listed platforms are packed.
- `npm/main/`: the `deadgraph` launcher package. It lists its platform packages in `optionalDependencies`, pinned to the same version.
- `npm/platform/`: a short README for each platform package.
- `build.js`: reads the version from `crates/deadgraph/Cargo.toml`, copies each release binary into its platform package, writes the `package.json` files, and runs `npm pack`.
- `test/install-test.sh`: installs the tarballs into a fresh project and runs the result.

## Build and test (Linux x64)

```bash
cargo build --release -p deadgraph --target x86_64-unknown-linux-musl
node packaging/build.js
bash packaging/test/install-test.sh
```

The binary is linked statically against musl, so one build runs on both Debian and Alpine.

## Rules

- No install script. The binary is never downloaded at install time.
- Exact version pins: `optionalDependencies` use the same version as the package itself.
- `repository` in every `package.json` is `https://github.com/deadgraph/deadgraph`.
- The launcher reports a missing platform package with its platform, the package name, and the usual causes.
- `DEADGRAPH_BINARY` runs a binary you built yourself.

## Placeholders (owner decision)

- Main package name: `deadgraph`. It may already be taken on npm.
- Platform package names: `deadgraph-linux-x64`, unscoped. The scope `@<scope>` is not chosen yet. When the owner chooses one, change the names in `platforms.json` and in the launcher's `PLATFORM_PACKAGES`.

## Pending (not built or tested here)

- linux-arm64, darwin-x64, darwin-arm64, win32-x64, win32-arm64. Each needs its own build, a run on its own OS, and a test in CI.
- Publishing: platform packages first, then the main package. Trusted Publishing needs npm 11.5.1 or later, Node 22.14.0 or later, and `id-token: write`. The first version of each package is published by hand.
