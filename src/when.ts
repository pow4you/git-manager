// Local date and time helpers for the queue and the redate dialog: values of date fields and
// moments to start from. How a time is shown is in format.ts. Times are Unix seconds.

const pad = (n: number) => String(n).padStart(2, "0");

/** Value for `<input type="datetime-local">`. */
export function toLocalInput(secs: number): string {
  const d = new Date(secs * 1000);
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

/** Value for `<input type="date">`. */
export function toDateInput(secs: number): string {
  return toLocalInput(secs).slice(0, 10);
}

/** Parse a datetime-local or date value as local time. */
export function fromLocalInput(value: string): number | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})(?:T(\d{2}):(\d{2}))?$/.exec(value);
  if (!m) return null;
  const d = new Date(+m[1], +m[2] - 1, +m[3], +(m[4] ?? 0), +(m[5] ?? 0));
  return Math.floor(d.getTime() / 1000);
}

export function nowSecs(): number {
  return Math.floor(Date.now() / 1000);
}

/** The next full hour from now, at least 15 minutes away. */
export function nextHour(): number {
  const d = new Date(Date.now() + 15 * 60_000);
  d.setMinutes(0, 0, 0);
  d.setHours(d.getHours() + 1);
  return Math.floor(d.getTime() / 1000);
}

/** Minutes east of UTC at that moment (daylight saving included). */
export function offsetAt(secs: number): number {
  return -new Date(secs * 1000).getTimezoneOffset();
}
