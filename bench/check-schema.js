#!/usr/bin/env node
'use strict';

// Checks that `deadgraph init` writes a config that the JSON Schema accepts, and
// that the schema rejects a config with a mistake in it.
// Usage: node bench/check-schema.js [deadgraph binary]
// Exits 1 if a check fails.

const { spawnSync } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');
const Ajv2020 = require('ajv/dist/2020');

const root = path.resolve(__dirname, '..');
const bin = path.resolve(process.argv[2] || path.join(root, 'target/x86_64-unknown-linux-musl/release/deadgraph'));
const schema = JSON.parse(fs.readFileSync(path.join(root, 'schemas/deadgraph.schema.json'), 'utf8'));
const work = path.join(root, 'target/bench-schema');

// `init` writes JSON with whole-line `//` comments. Remove them, then parse.
function parseJsonc(text) {
  const clean = text
    .split('\n')
    .filter((line) => !line.trimStart().startsWith('//'))
    .join('\n');
  return JSON.parse(clean);
}

function project(name, files) {
  const dir = path.join(work, name);
  fs.rmSync(dir, { recursive: true, force: true });
  for (const [rel, body] of Object.entries(files)) {
    fs.mkdirSync(path.dirname(path.join(dir, rel)), { recursive: true });
    fs.writeFileSync(path.join(dir, rel), body);
  }
  return dir;
}

const ajv = new Ajv2020({ strict: true, allErrors: true });
const validate = ajv.compile(schema);
let failures = 0;
function check(label, ok, detail = '') {
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${label}${detail ? ' ' + detail : ''}`);
  if (!ok) failures++;
}

// 1. Generated configs are valid.
const samples = {
  nest: project('nest', {
    'package.json': JSON.stringify({ name: 'n', main: 'src/main.ts', dependencies: { '@nestjs/core': '^10.0.0' } }),
    'src/main.ts': "import { NestFactory } from '@nestjs/core';\nNestFactory.create;\n",
  }),
  plain: project('plain', {
    'package.json': JSON.stringify({ name: 'p', main: 'src/index.ts' }),
    'src/index.ts': 'export const a = 1;\n',
  }),
  noEntry: project('no-entry', {
    'src/lonely.ts': 'export const b = 2;\n',
  }),
};
for (const [name, dir] of Object.entries(samples)) {
  const r = spawnSync(bin, ['init', '--path', dir, '--force'], { encoding: 'utf8' });
  check(`init runs for ${name}`, r.status === 0, r.stderr.trim());
  const text = fs.readFileSync(path.join(dir, 'deadgraph.json'), 'utf8');
  let config;
  try {
    config = parseJsonc(text);
  } catch (e) {
    check(`init output parses for ${name}`, false, e.message);
    continue;
  }
  const ok = validate(config);
  check(`init output is valid for ${name}`, ok, ok ? '' : ajv.errorsText(validate.errors));
}

// 2. The schema rejects mistakes.
const bad = {
  unknownKey: { entries: ['src/index.ts'] },
  badRule: { rules: { 'unused-file': 'fatal' } },
  badCode: { rules: { 'no-such-code': 'warn' } },
  badFrameworks: { frameworks: { nestjs: 'yes' } },
  badConfidence: { minConfidence: 'certain' },
  badEntry: { entry: 'src/index.ts' },
};
for (const [name, config] of Object.entries(bad)) {
  check(`schema rejects ${name}`, validate(config) === false);
}

if (failures) {
  console.error(`${failures} check(s) failed`);
  process.exit(1);
}
console.log('schema checks passed');
