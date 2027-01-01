import { formatLegacyDate } from './date';
// padLabel is used only by formatLegacyDate, which is itself dead.
export function padLabel(s: string) { return s.padStart(8); }
export const helper = () => padLabel(formatLegacyDate(new Date()));
