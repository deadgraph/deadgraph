#!/usr/bin/env node
'use strict';

// Token cost of deadgraph's agent output, against Knip's compact reporter.
// Usage: node bench/run-tokens.js [deadgraph binary]
// Writes bench/results/tokens.json and bench/results/tokens.md.
// Tokens are counted with gpt-tokenizer (o200k_base), a pinned version. Counts are
// for one tokenizer only; another model will count differently.

const { spawnSync, execFileSync } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');
const { encode } = require('gpt-tokenizer/encoding/o200k_base');

const root = path.resolve(__dirname, '..');
const bin = path.resolve(process.argv[2] || path.join(root, 'target/x86_64-unknown-linux-musl/release/deadgraph'));
const knip = path.join(__dirname, 'node_modules', '.bin', 'knip');
const results = path.join(__dirname, 'results');
fs.mkdirSync(results, { recursive: true });

// Knip reports unused files and exports, and unused exported types. Deadgraph's
// unnecessary-export is an export Knip also reports as unused, so it is counted too.
const SUPPORTED = new Set(['unused-file', 'unused-export', 'unnecessary-export', 'unused-type-export']);

function dg(args) {
  const r = spawnSync(bin, args, { encoding: 'utf8', maxBuffer: 1 << 30 });
  return r.stdout;
}

// Knip's compact reporter: a heading with a count, then `path: name, name` lines.
function parseKnipCompact(text) {
  const pairs = [];
  let mode = null;
  for (const line of text.split('\n')) {
    if (/^Unused files \(\d+\)/.test(line)) mode = 'file';
    else if (/^Unused exports \(\d+\)/.test(line) || /^Unused exported types \(\d+\)/.test(line)) mode = 'export';
    else if (/^[A-Za-z].*\(\d+\)\s*$/.test(line)) mode = null;
    else if (mode && line.includes(': ')) {
      const i = line.indexOf(': ');
      const file = line.slice(0, i).trim();
      // Knip adds a qualifier in parentheses, such as `nsUnused (ns)`. The name is the part before it.
      const names = line
        .slice(i + 2)
        .split(', ')
        .map((s) => s.replace(/\s*\(.*\)\s*$/, '').trim())
        .filter(Boolean);
      if (mode === 'file') pairs.push([file, file]);
      else for (const n of names) pairs.push([file, n]);
    }
  }
  return pairs;
}

function targets() {
  const out = [
    { name: 'fixtures/agent-format', dir: path.join(root, 'fixtures/agent-format') },
    { name: 'fixtures/symbols', dir: path.join(root, 'fixtures/symbols') },
  ];
  for (const n of [200, 2000]) {
    const dir = path.join(root, 'target/bench', `synthetic-${n}`);
    execFileSync('node', [path.join(__dirname, 'gen-project.js'), dir, String(n), '7'], { stdio: 'ignore' });
    out.push({ name: `synthetic-${n} (seed 7)`, dir });
  }
  return out;
}

const rows = [];
for (const t of targets()) {
  const full = dg(['--format', 'agent', '--max-tokens', '0', t.dir]);
  const defaultBudget = dg(['--format', 'agent', t.dir]);
  const sub = dg(['--format', 'agent', '--max-tokens', '0', '--code', [...SUPPORTED].join(','), t.dir]);
  const json = JSON.parse(dg(['--format', 'json', t.dir]));
  const knipRun = spawnSync(knip, ['--reporter', 'compact'], { cwd: t.dir, encoding: 'utf8', maxBuffer: 1 << 30 });
  const knipOut = knipRun.stdout;

  const dgPairs = json.issues
    .filter((i) => SUPPORTED.has(i.code))
    .map((i) => [i.file, i.code === 'unused-file' ? i.file : i.symbol]);
  const knipPairs = parseKnipCompact(knipOut);
  const key = (p) => `${p[0]}\t${p[1]}`;
  const dgSet = new Set(dgPairs.map(key));
  const kSet = new Set(knipPairs.map(key));
  const overlap = [...dgSet].filter((k) => kSet.has(k)).length;

  const bytes = Buffer.byteLength(full, 'utf8');
  const actual = encode(full).length;
  const estimate = Math.ceil(bytes / 2);
  const subTokens = encode(sub).length;
  const knipTokens = encode(knipOut).length;
  const subIssues = dgPairs.length;
  const row = {
    target: t.name,
    deadgraphIssues: json.issues.length,
    deadgraphSupportedIssues: subIssues,
    deadgraphAgentTokens: actual,
    deadgraphAgentBytes: bytes,
    deadgraphEstimateTokens: estimate,
    deadgraphActualOverEstimate: Number((actual / estimate).toFixed(3)),
    deadgraphDefaultBudgetTokens: encode(defaultBudget).length,
    deadgraphSupportedTokens: subTokens,
    knipItems: knipPairs.length,
    knipTokens,
    sharedItems: overlap,
    deadgraphTokensPerItem: Number((subTokens / subIssues).toFixed(2)),
    knipTokensPerItem: Number((knipTokens / knipPairs.length).toFixed(2)),
  };
  row.ratioPerItem = Number((row.deadgraphTokensPerItem / row.knipTokensPerItem).toFixed(3));
  rows.push(row);
}

const env = {
  node: process.version,
  deadgraph: spawnSync(bin, ['--version'], { encoding: 'utf8' }).stdout.trim(),
  knip: require(path.join(__dirname, 'node_modules/knip/package.json')).version,
  gptTokenizer: require(path.join(__dirname, 'node_modules/gpt-tokenizer/package.json')).version,
  tokenizer: 'o200k_base',
};
fs.writeFileSync(path.join(results, 'tokens.json'), JSON.stringify({ env, rows }, null, 2) + '\n');

const table = [
  '| target | deadgraph issues (supported) | agent tokens (full) | est. tokens | actual/est. | knip items | shared items | deadgraph tokens/item | knip tokens/item | ratio |',
  '|---|---|---|---|---|---|---|---|---|---|',
  ...rows.map((r) =>
    `| ${r.target} | ${r.deadgraphIssues} (${r.deadgraphSupportedIssues}) | ${r.deadgraphAgentTokens} | ${r.deadgraphEstimateTokens} | ${r.deadgraphActualOverEstimate} | ${r.knipItems} | ${r.sharedItems} | ${r.deadgraphTokensPerItem} | ${r.knipTokensPerItem} | ${r.ratioPerItem} |`,
  ),
].join('\n');
fs.writeFileSync(
  path.join(results, 'tokens.md'),
  `# Token cost\n\nEnvironment: ${env.node}, ${env.deadgraph}, knip ${env.knip}, gpt-tokenizer ${env.gptTokenizer} (${env.tokenizer}).\n\n` +
    `Supported codes: unused-file, unused-export, unnecessary-export, unused-type-export. ` +
    `"ratio" is deadgraph tokens per item divided by Knip tokens per item. The SPEC threshold is 1.2.\n\n${table}\n`,
);
console.log(table);
