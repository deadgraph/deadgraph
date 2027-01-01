#!/usr/bin/env node
'use strict';

// Writes a deterministic synthetic TypeScript project for benchmarks.
// Usage: node gen-project.js <outDir> <files> [seed]
// The same arguments always give the same files, byte for byte.

const fs = require('node:fs');
const path = require('node:path');

const [outDir, countArg, seedArg = '1'] = process.argv.slice(2);
if (!outDir || !countArg) {
  console.error('usage: gen-project.js <outDir> <files> [seed]');
  process.exit(2);
}
const count = Number(countArg);
let state = Number(seedArg) >>> 0;
// mulberry32: a small, fixed PRNG, so the output does not depend on the Node version.
function rand() {
  state = (state + 0x6d2b79f5) >>> 0;
  let t = state;
  t = Math.imul(t ^ (t >>> 15), t | 1);
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}

fs.rmSync(outDir, { recursive: true, force: true });
const src = path.join(outDir, 'src');
fs.mkdirSync(src, { recursive: true });
fs.writeFileSync(
  path.join(outDir, 'package.json'),
  JSON.stringify({ name: `synthetic-${count}`, private: true, main: 'src/index.ts' }, null, 2) + '\n',
);

const pad = (n) => String(n).padStart(5, '0');
const roots = new Set();
for (let i = 0; i < count; i++) {
  const imports = [];
  // Each file imports up to two earlier files, so the graph is acyclic.
  const n = i === 0 ? 0 : Math.floor(rand() * 3);
  for (let k = 0; k < n; k++) {
    const j = Math.floor(rand() * i);
    imports.push(`import { value${j} } from './m${pad(j)}';`);
  }
  let body = imports.join('\n');
  if (body) body += '\n\n';
  body += `export const value${i} = ${i};\n`;
  body += `export function helper${i}(x: number): number {\n  return x + ${i};\n}\n`;
  body += `export const unusedConst${i} = ${i * 2};\n`;
  fs.writeFileSync(path.join(src, `m${pad(i)}.ts`), body);
  if (rand() < 0.1) roots.add(i);
}
// Roughly one file in ten is a root. Everything not reachable from the roots is dead.
const rootList = [...roots].sort((a, b) => a - b);
const entry = rootList.map((i) => `import { value${i} } from './m${pad(i)}';`).join('\n');
fs.writeFileSync(path.join(src, 'index.ts'), (entry || '') + '\nconsole.log("entry");\n');
console.log(`wrote ${count} modules, ${rootList.length} entry imports to ${outDir}`);
