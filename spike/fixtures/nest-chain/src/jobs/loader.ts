// Loads job modules by a computed name; cannot be resolved statically.
export async function load(name: string) {
  return import(`./${name}`);
}
