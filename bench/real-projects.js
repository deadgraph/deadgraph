#!/usr/bin/env node
'use strict';

// Runs deadgraph on published npm packages at pinned versions, and reports high-confidence
// issues with a mechanical check. For each issue, the check looks for the symbol (or the
// file's base name) in other files of the same package. A hit is a candidate false positive.
// It is a screen, not a verdict: each candidate still needs a reading of the code.
// Usage: node bench/real-projects.js [deadgraph binary]
// Needs network access to the npm registry. Writes bench/results/real-projects.{json,md}.

const { execFileSync, spawnSync } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');

const root = path.resolve(__dirname, '..');
const bin = path.resolve(process.argv[2] || path.join(root, 'target/x86_64-unknown-linux-musl/release/deadgraph'));
const work = path.join(root, 'target/real');
const results = path.join(__dirname, 'results');
fs.mkdirSync(results, { recursive: true });

// Pinned versions. Each ships TypeScript or JavaScript source next to its build output.
const PACKAGES = [
  { name: 'zod', version: '4.6.7' },
  { name: 'date-fns', version: '4.4.0' },
  { name: 'immer', version: '11.2.26' },
  { name: 'valibot', version: '1.6.0' },
  { name: 'ts-pattern', version: '5.9.2' },
  { name: 'superjson', version: '2.2.7' },
  // NestJS starters, the only NestJS packages on the registry that ship .ts source.
  { name: 'nest-starter', version: '0.0.1' },
  { name: 'nestjs-starter-kiit', version: '1.1.0' },
];

function fetch({ name, version }) {
  const dir = path.join(work, `${name}-${version}`);
  fs.rmSync(dir, { recursive: true, force: true });
  fs.mkdirSync(dir, { recursive: true });
  execFileSync('npm', ['pack', `${name}@${version}`, '--silent'], { cwd: dir, stdio: ['ignore', 'ignore', 'inherit'] });
  const tgz = fs.readdirSync(dir).find((f) => f.endsWith('.tgz'));
  execFileSync('tar', ['-xzf', tgz], { cwd: dir });
  fs.rmSync(path.join(dir, tgz));
  return path.join(dir, 'package');
}

function listFiles(root, dir = root, out = []) {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) listFiles(root, p, out);
    else if (/\.(c|m)?[jt]sx?$/.test(e.name)) out.push(path.relative(root, p));
  }
  return out;
}

function escapeRe(s) {
  return s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

const summary = [];
for (const spec of PACKAGES) {
  const pkgDir = fetch(spec);
  const run = spawnSync(bin, ['--format', 'json', pkgDir], { encoding: 'utf8', maxBuffer: 1 << 30 });
  const report = JSON.parse(run.stdout);
  const files = listFiles(pkgDir);
  const sources = new Map(files.map((f) => [f, fs.readFileSync(path.join(pkgDir, f), 'utf8')]));

  const high = report.issues.filter((i) => i.confidence === 'high');
  const byCode = {};
  for (const i of high) byCode[i.code] = (byCode[i.code] || 0) + 1;

  const checked = high.filter((i) => i.code !== 'unlisted-dependency');
  const candidates = [];
  for (const i of checked) {
    const base = path.basename(i.file).replace(/\.(d\.)?(c|m)?[jt]s$/, '');
    const re = i.symbol
      ? new RegExp(`\\b${escapeRe(i.symbol)}\\b`)
      : new RegExp(`[\\/"'.]${escapeRe(base)}[\\/"'.]`);
    const hits = [...sources.keys()].filter((f) => f !== i.file && re.test(sources.get(f)));
    if (hits.length > 0) candidates.push({ code: i.code, file: i.file, symbol: i.symbol || null, referencedIn: hits.slice(0, 3) });
  }

  summary.push({
    package: `${spec.name}@${spec.version}`,
    sourceFiles: files.length,
    issuesTotal: report.issues.length,
    highByCode: byCode,
    highChecked: checked.length,
    candidateFalsePositives: candidates.length,
    candidates,
  });
  console.error(`done ${spec.name}@${spec.version}`);
}

fs.writeFileSync(path.join(results, 'real-projects.json'), JSON.stringify({ deadgraph: spawnSync(bin, ['--version'], { encoding: 'utf8' }).stdout.trim(), summary }, null, 2) + '\n');
const lines = [
  '# Real npm packages (high confidence)',
  '',
  'Each package is published with its source. The check is mechanical: a high-confidence issue counts as a candidate when its symbol, or the base name of its file, appears in another file of the same package. `unlisted-dependency` is excluded from the check, because it depends on which `package.json` is analysed.',
  '',
  '| package | source files | high issues by code | high checked | candidates |',
  '|---|---|---|---|---|',
  ...summary.map((s) => `| ${s.package} | ${s.sourceFiles} | ${Object.entries(s.highByCode).map(([k, v]) => `${k} ${v}`).join(', ')} | ${s.highChecked} | ${s.candidateFalsePositives} |`),
  '',
];
fs.writeFileSync(path.join(results, 'real-projects.md'), lines.join('\n'));
console.log(lines.join('\n'));
