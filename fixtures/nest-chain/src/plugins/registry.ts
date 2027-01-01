// A plugin path that is only known at runtime. Static analysis cannot resolve it.
export async function loadPlugin(name: string) {
  return import(resolvePluginPath(name));
}

declare function resolvePluginPath(name: string): string;
