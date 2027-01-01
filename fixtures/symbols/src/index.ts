// Every import form from SPEC section 8. Comments name the case.
import hello, { usedNamed } from './forms/defaults';           // default + named
import { usedNamed as usedAgain } from './forms/named';        // named
import * as ns from './forms/ns';                              // namespace, static access only
import './forms/side';                                         // side effect only
import type { UsedType } from './forms/types';                 // import type
import { type Inline, inlineVal } from './forms/inline';       // inline type specifier
import { renamed } from './exp/rename';                        // renamed export
import { barrelA, leafNs, barrelC } from './exp/barrel';       // re-export, export *, export * as
import { deepUsed } from './exp/outer';                        // re-export through two levels
import { fromA } from './exp/cyc-a';                           // export * in a cycle
import { named } from './exp/defaults';                        // default export left unused
import { usesLocal } from './exp/local';                       // export used only in its file
import * as esc from './ns/escape';                            // namespace object escapes
import { cjsA } from './cjs/lib';                              // CommonJS consumer
import { Svc } from './decor/svc';                             // decorators + metadata
import { prodUse } from './test-only/mixed';                   // production use
import './types/global';                                       // declare global
import './dep-static';                                         // plain side effect, no export
import './broken';                                             // file with a syntax error
import { CfgType } from './types/tof';                          // typeof
import { Merged } from './types/merge';                         // declaration merging
const { cjsB } = require('./cjs/lib');                         // CommonJS destructuring from require

declare function sink(x: unknown): void;

export type Shape2 = import('./types/shape').Shape;            // import() in a type position
export const lazy = () => import('./dyn/static-target');       // static import(): module escapes
export const load = (n: string) => import(`./dyn/plugins/${n}`); // fixed prefix: all matches alive

export const all = [
  hello, usedNamed, usedAgain, ns.nsUsed, inlineVal, renamed, barrelA, leafNs.leafA, barrelC,
  deepUsed, fromA, named, usesLocal, cjsA, Svc, prodUse, lazy, load, sink, esc,
];
export type Used = UsedType | Inline | Shape2 | CfgType | Merged;
export const cjsUsed = cjsB;
