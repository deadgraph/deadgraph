#!/usr/bin/env node
'use strict';

// Writes a synthetic TypeScript project whose dead code is known by construction, and
// writes the answer next to it as truth.json. Usage: node gen-truth.js <outDir> <modules> [seed]
// The same arguments give the same files, byte for byte.
// Each kind of module has a fixed expected outcome. Those outcomes are written to truth.json
// before any tool runs, and the tools are scored against them, never the other way round.

const fs = require('node:fs');
const path = require('node:path');

const [outDir, countArg, seedArg = '1'] = process.argv.slice(2);
if (!outDir || !countArg) {
  console.error('usage: gen-truth.js <outDir> <modules> [seed]');
  process.exit(2);
}
const count = Number(countArg);
let state = Number(seedArg) >>> 0;
function rand() {
  state = (state + 0x6d2b79f5) >>> 0;
  let t = state;
  t = Math.imul(t ^ (t >>> 15), t | 1);
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}

fs.rmSync(outDir, { recursive: true, force: true });
const write = (rel, text) => {
  const p = path.join(outDir, rel);
  fs.mkdirSync(path.dirname(p), { recursive: true });
  fs.writeFileSync(p, text);
};

// Kinds, in a fixed order. Each is a small pattern with one expected result.
const KINDS = [
  'used-export',     // app imports one export, the other export is dead        -> unused-export (dead name)
  'dead-file',       // nothing imports the file                                -> unused-file
  'barrel',          // barrel re-exports with export *, app uses it            -> nothing
  'dynamic',         // app loads the module with import()                      -> nothing
  'type-only',       // app uses a type through import type                     -> nothing
  'reexport-chain',  // a re-exported name reached through two barrels          -> nothing
  'namespace',       // app reads one member of import * as ns                  -> the other member is dead
  'renamed',         // a name re-exported under another name, app uses the alias -> nothing
];

const truth = { files: [], exports: [], dependencies: [], notes: {} };
const appImports = [];
const counts = {};
for (let i = 0; i < count; i++) {
  const kind = KINDS[Math.floor(rand() * KINDS.length)];
  counts[kind] = (counts[kind] || 0) + 1;
  const id = String(i).padStart(4, '0');
  switch (kind) {
    case 'used-export': {
      write(`src/lib/u${id}.ts`, `export const used${id} = ${i};\nexport const dead${id} = ${i + 1};\n`);
      appImports.push(`import { used${id} } from './lib/u${id}';\nexport const a${id} = used${id};`);
      truth.exports.push({ file: `src/lib/u${id}.ts`, name: `dead${id}`, dead: true });
      truth.exports.push({ file: `src/lib/u${id}.ts`, name: `used${id}`, dead: false });
      break;
    }
    case 'dead-file': {
      write(`src/lib/d${id}.ts`, `export const d${id} = ${i};\n`);
      truth.files.push({ file: `src/lib/d${id}.ts`, dead: true });
      break;
    }
    case 'barrel': {
      write(`src/barrel/b${id}.ts`, `export const b${id} = ${i};\n`);
      write(`src/barrel/index${id}.ts`, `export * from './b${id}';\n`);
      appImports.push(`import { b${id} } from './barrel/index${id}';\nexport const c${id} = b${id};`);
      truth.exports.push({ file: `src/barrel/b${id}.ts`, name: `b${id}`, dead: false });
      break;
    }
    case 'dynamic': {
      write(`src/lazy/y${id}.ts`, `export const y${id} = ${i};\nexport const yOther${id} = ${i};\n`);
      appImports.push(`export const load${id} = () => import('./lazy/y${id}');`);
      // A static import() returns the module, so every export counts as used.
      truth.exports.push({ file: `src/lazy/y${id}.ts`, name: `y${id}`, dead: false });
      truth.exports.push({ file: `src/lazy/y${id}.ts`, name: `yOther${id}`, dead: false });
      break;
    }
    case 'type-only': {
      write(`src/types/t${id}.ts`, `export interface T${id} { v: number }\n`);
      appImports.push(`import type { T${id} } from './types/t${id}';\nexport const tt${id}: T${id} = { v: ${i} };`);
      truth.exports.push({ file: `src/types/t${id}.ts`, name: `T${id}`, dead: false });
      break;
    }
    case 'namespace': {
      write(`src/ns/n${id}.ts`, `export const nUsed${id} = ${i};\nexport const nDead${id} = ${i + 1};\n`);
      appImports.push(`import * as ns${id} from './ns/n${id}';\nexport const nn${id} = ns${id}.nUsed${id};`);
      truth.exports.push({ file: `src/ns/n${id}.ts`, name: `nUsed${id}`, dead: false });
      truth.exports.push({ file: `src/ns/n${id}.ts`, name: `nDead${id}`, dead: true });
      break;
    }
    case 'renamed': {
      write(`src/ren/r${id}.ts`, `export const rOrig${id} = ${i};\n`);
      write(`src/ren/rr${id}.ts`, `export { rOrig${id} as rAlias${id} } from './r${id}';\n`);
      appImports.push(`import { rAlias${id} } from './ren/rr${id}';\nexport const rr${id} = rAlias${id};`);
      truth.exports.push({ file: `src/ren/r${id}.ts`, name: `rOrig${id}`, dead: false });
      break;
    }
    case 'reexport-chain': {
      write(`src/chain/c${id}.ts`, `export const chain${id} = ${i};\n`);
      write(`src/chain/mid${id}.ts`, `export { chain${id} } from './c${id}';\n`);
      write(`src/chain/top${id}.ts`, `export * from './mid${id}';\n`);
      appImports.push(`import { chain${id} } from './chain/top${id}';\nexport const r${id} = chain${id};`);
      truth.exports.push({ file: `src/chain/c${id}.ts`, name: `chain${id}`, dead: false });
      break;
    }
  }
}

// Dependencies: three are imported, three are listed and never imported.
write('src/deps.ts', `import { a } from 'lodash-es';\nimport { b } from 'date-fns';\nimport { c } from 'zod';\nexport const deps = [a, b, c];\n`);
const used = ['lodash-es', 'date-fns', 'zod'];
const unused = ['left-pad-fake', 'old-util-fake', 'never-used-fake'];
truth.dependencies = unused.map((name) => ({ name, dead: true })).concat(used.map((name) => ({ name, dead: false })));
write('package.json', JSON.stringify({
  name: `truth-${count}`,
  private: true,
  main: 'src/index.ts',
  dependencies: Object.fromEntries([...used, ...unused].map((n) => [n, '1.0.0'])),
}, null, 2) + '\n');

// src/consumer/index.ts sits one folder down, so its relative specifiers start with ../.
// The folder is not named app: SPEC section 9 treats src/app as an entry convention.
const fromApp = (line) => line.replace(/from '\.\//g, "from '../").replace(/import\('\.\//g, "import('../");
write('src/consumer/index.ts', appImports.map(fromApp).join('\n') + '\n');
// Nothing imports the consumer's own exports, so each one is dead.
for (const m of appImports.join('\n').matchAll(/export const (\w+)/g)) {
  truth.exports.push({ file: 'src/consumer/index.ts', name: m[1], dead: true });
}
write('src/index.ts', `export * from './deps';\nimport './consumer/index';\n`);
write('truth.json', JSON.stringify({ seed: Number(seedArg), modules: count, kinds: counts, ...truth }, null, 2) + '\n');
console.log(`wrote ${count} modules to ${outDir}: ${JSON.stringify(counts)}`);
