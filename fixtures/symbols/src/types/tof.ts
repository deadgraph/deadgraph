// typeof on a local value: the local is used, and the exported type is used by index.ts.
const cfgVal = { a: 1 };
export type CfgType = typeof cfgVal;
