#!/usr/bin/env node
'use strict';

// Wall-clock time of deadgraph and Knip on the synthetic projects. Median of several runs.
// Usage: node bench/run-speed.js [deadgraph binary] [runs]
// Writes bench/results/speed.json and bench/results/speed.md.

const { spawnSync, execFileSync } = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');

const root = path.resolve(__dirname, '..');
const bin = path.resolve(process.argv[2] || path.join(root, 'target/x86_64-unknown-linux-musl/release/deadgraph'));
const runs = Number(process.argv[3] || 5);
const knip = path.join(__dirname, 'node_modules', '.bin', 'knip');
const results = path.join(__dirname, 'results');
fs.mkdirSync(results, { recursive: true });

function timeOf(cmd, args, cwd) {
  const times = [];
  for (let i = 0; i < runs; i++) {
    const t0 = process.hrtime.bigint();
    spawnSync(cmd, args, { cwd, stdio: 'ignore' });
    times.push(Number(process.hrtime.bigint() - t0) / 1e6);
  }
  times.sort((a, b) => a - b);
  const median = times[Math.floor(times.length / 2)];
  return { medianMs: Math.round(median), minMs: Math.round(times[0]), maxMs: Math.round(times[times.length - 1]) };
}

const rows = [];
for (const n of [200, 2000, 10000]) {
  const dir = path.join(root, 'target/bench', `synthetic-${n}`);
  execFileSync('node', [path.join(__dirname, 'gen-project.js'), dir, String(n), '7'], { stdio: 'ignore' });
  const dg = timeOf(bin, ['--format', 'agent', '--max-tokens', '0', dir], dir);
  const kn = timeOf(knip, ['--reporter', 'compact'], dir);
  rows.push({ files: n, deadgraph: dg, knip: kn });
  console.error(`done ${n} files`);
}

const cpu = os.cpus()[0]?.model ?? 'unknown';
const env = {
  node: process.version,
  deadgraph: spawnSync(bin, ['--version'], { encoding: 'utf8' }).stdout.trim(),
  knip: require(path.join(__dirname, 'node_modules/knip/package.json')).version,
  cpu,
  cores: os.cpus().length,
  platform: `${process.platform}-${process.arch}`,
  runs,
};
fs.writeFileSync(path.join(results, 'speed.json'), JSON.stringify({ env, rows }, null, 2) + '\n');
const table = [
  '| files | deadgraph median (min-max) | knip median (min-max) |',
  '|---|---|---|',
  ...rows.map(
    (r) =>
      `| ${r.files} | ${r.deadgraph.medianMs} ms (${r.deadgraph.minMs}-${r.deadgraph.maxMs}) | ${r.knip.medianMs} ms (${r.knip.minMs}-${r.knip.maxMs}) |`,
  ),
].join('\n');
fs.writeFileSync(
  path.join(results, 'speed.md'),
  `# Speed\n\nEnvironment: ${env.platform}, ${env.cores} cores (${env.cpu}), ${env.node}, ${env.deadgraph}, knip ${env.knip}. ${runs} runs per cell, wall clock, including process start.\n\n${table}\n`,
);
console.log(table);
