// A decorator the analyser does not know. Its target must count as alive.
export function CustomThing() {
  return (_target: unknown, _key: string) => {};
}
