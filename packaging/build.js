#!/usr/bin/env node
'use strict';

// Builds the npm packages from the release binaries and packs them into tarballs.
// Usage: node packaging/build.js
// Needs: a release build per platform in platforms.json, for example
//   cargo build --release -p deadgraph --target x86_64-unknown-linux-musl
// Output: target/npm/<package>/ (the package folders) and target/npm/tarballs/*.tgz.
// Nothing is published. Publishing is a separate, owner-approved step.

const fs = require('node:fs');
const path = require('node:path');
const { execFileSync } = require('node:child_process');

const root = path.resolve(__dirname, '..');
const outRoot = path.join(root, 'target', 'npm');
const tarballs = path.join(outRoot, 'tarballs');
const repository = {
  type: 'git',
  url: 'git+https://github.com/deadgraph/deadgraph.git',
};

function readVersion() {
  const cargo = fs.readFileSync(path.join(root, 'crates', 'deadgraph', 'Cargo.toml'), 'utf8');
  const m = cargo.match(/^version\s*=\s*"([^"]+)"/m);
  if (!m) throw new Error('cannot read the version from crates/deadgraph/Cargo.toml');
  return m[1];
}

function writeJson(file, value) {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, JSON.stringify(value, null, 2) + '\n');
}

function copyLicence(dir) {
  fs.copyFileSync(path.join(root, 'LICENSE'), path.join(dir, 'LICENSE'));
}

function pack(dir) {
  fs.mkdirSync(tarballs, { recursive: true });
  const out = execFileSync('npm', ['pack', '--json', '--pack-destination', tarballs], {
    cwd: dir,
    encoding: 'utf8',
  });
  const [info] = JSON.parse(out);
  return path.join(tarballs, info.filename);
}

function main() {
  const version = readVersion();
  const platforms = JSON.parse(fs.readFileSync(path.join(__dirname, 'platforms.json'), 'utf8'));
  const optionalDependencies = {};
  const packed = [];

  for (const [key, p] of Object.entries(platforms)) {
    if (key.startsWith('_')) continue;
    const built = path.join(root, 'target', p.triple, 'release', p.exe);
    if (!fs.existsSync(built)) {
      throw new Error(`no binary for ${key}: ${built}. Build it first.`);
    }
    const dir = path.join(outRoot, p.package);
    fs.rmSync(dir, { recursive: true, force: true });
    fs.mkdirSync(path.join(dir, 'bin'), { recursive: true });
    const exe = path.join(dir, 'bin', p.exe);
    fs.copyFileSync(built, exe);
    fs.chmodSync(exe, 0o755);
    fs.accessSync(exe, fs.constants.X_OK);
    writeJson(path.join(dir, 'package.json'), {
      name: p.package,
      version,
      description: `deadgraph binary for ${key}. Installed by the deadgraph package.`,
      license: 'MIT',
      repository,
      os: [p.os],
      cpu: [p.cpu],
      files: ['bin/', 'README.md', 'LICENSE'],
    });
    fs.copyFileSync(path.join(root, 'packaging', 'npm', 'platform', 'README.md'), path.join(dir, 'README.md'));
    copyLicence(dir);
    optionalDependencies[p.package] = version;
    packed.push(pack(dir));
  }

  const main = path.join(outRoot, 'deadgraph');
  fs.rmSync(main, { recursive: true, force: true });
  fs.mkdirSync(path.join(main, 'bin'), { recursive: true });
  fs.copyFileSync(path.join(root, 'packaging', 'npm', 'main', 'bin', 'deadgraph.js'), path.join(main, 'bin', 'deadgraph.js'));
  fs.chmodSync(path.join(main, 'bin', 'deadgraph.js'), 0o755);
  fs.copyFileSync(path.join(root, 'packaging', 'npm', 'main', 'README.md'), path.join(main, 'README.md'));
  copyLicence(main);
  // The config that `deadgraph init` writes points at this file.
  fs.copyFileSync(path.join(root, 'schemas', 'deadgraph.schema.json'), path.join(main, 'schema.json'));
  writeJson(path.join(main, 'package.json'), {
    name: 'deadgraph',
    version,
    description: 'Find dead code in JavaScript and TypeScript projects',
    license: 'MIT',
    repository,
    keywords: ['dead-code', 'unused', 'unused-exports', 'javascript', 'typescript', 'nestjs', 'lint'],
    bin: { deadgraph: 'bin/deadgraph.js' },
    files: ['bin/deadgraph.js', 'schema.json', 'README.md', 'LICENSE'],
    engines: { node: '>=18' },
    optionalDependencies,
  });
  packed.unshift(pack(main));

  for (const t of packed) console.log(t);
}

main();
