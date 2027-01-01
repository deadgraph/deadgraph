// TypeScript resolves ./types.ts to types.d.ts when there is no types.ts.
import type { Shape } from './types.ts';
export const area = (s: Shape) => s.sides;
