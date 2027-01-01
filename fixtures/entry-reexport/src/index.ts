// The package publishes everything re-exported here, so a1 and a2 are used,
// and so is the renamed b. unusedB is not re-exported, so it is dead.
export * from './lib/a';
export { b as renamedB } from './lib/b';
