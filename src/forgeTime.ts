// Times of pipeline runs and releases, which the forges give as ISO 8601 text.

/** Unix seconds of an ISO 8601 time; null when it does not parse. */
export function isoSecs(iso: string): number | null {
  const ms = Date.parse(iso);
  return Number.isNaN(ms) ? null : Math.floor(ms / 1000);
}

/** "42s", "3m 12s", "1h 4m": short, for a run's duration. */
export function shortDuration(secs: number): string {
  const s = Math.max(0, Math.round(secs));
  if (s < 60) return `${s}s`;
  const m = Math.floor(s / 60);
  if (m < 60) return s % 60 ? `${m}m ${s % 60}s` : `${m}m`;
  const h = Math.floor(m / 60);
  return m % 60 ? `${h}h ${m % 60}m` : `${h}h`;
}

/** How long a run took, or has been running; null when its times are missing. */
export function runDuration(startedAt: string, updatedAt: string, running: boolean, now = Date.now() / 1000): number | null {
  const start = isoSecs(startedAt);
  if (start === null) return null;
  const end = running ? now : isoSecs(updatedAt);
  return end === null ? null : Math.max(0, end - start);
}
