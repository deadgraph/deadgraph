// Each import below exercises one rule from SPEC section 7.
import { a } from './lib/ext-less';
import { b } from './lib/dot-js.js';
import { c } from './lib/esm.mjs';
import { d } from './lib/cjs.cjs';
import { e } from './lib/jsx.jsx';
import { f } from './lib/dir';
import { g } from '@lib/alias';
import { h } from '@base/thing';
import { i } from '@shared';
import { j } from '#internal/helper';
import { k } from 'resolve-rules/self';
import { l } from 'resolve-rules/feature/one';
import { cond } from 'resolve-rules/cond';
import { fs } from 'node:fs';
import { join } from 'path';
import './styles.css';
import data from './data.json';
import { missing } from './lib/missing';
import { missingAlias } from '@lib/missing-alias';

export const all = [a, b, c, d, e, f, g, h, i, j, k, l, cond, fs, join, data, missing, missingAlias];

// Dynamic import with a fixed string is a static edge.
export const lazy = () => import('./lib/lazy');
