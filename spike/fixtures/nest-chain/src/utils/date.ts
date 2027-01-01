export function formatDate(d: Date): string {
  return d.toISOString().slice(0, 10);
}

export function formatLegacyDate(d: Date): string {
  return d.toLocaleDateString();
}
