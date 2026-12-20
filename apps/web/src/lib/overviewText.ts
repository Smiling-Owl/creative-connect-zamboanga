export function formatCount(n: number): string {
  if (!Number.isFinite(n)) return '0';
  return Math.trunc(n).toLocaleString('en-US');
}

export function formatRatio(part: number, base: number, windowLabel?: string): string {
  if (!Number.isFinite(part) || !Number.isFinite(base) || base <= 0) {
    return '— (no records yet)';
  }
  const pct = Math.round((part / base) * 100);
  const core = `${formatCount(part)} of ${formatCount(base)} (${pct}%)`;
  return windowLabel ? `${core} · ${windowLabel}` : core;
}
