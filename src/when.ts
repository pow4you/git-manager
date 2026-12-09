// Local date and time helpers for the queue and the redate dialog. Times are Unix seconds.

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

const DAY = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTH = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** "Today 14:30", "Tomorrow 09:00", "Tue 10 Dec 09:00", "10 Dec 2025 09:00". */
export function formatWhen(secs: number, withSeconds = false): string {
  const d = new Date(secs * 1000);
  const time = `${pad(d.getHours())}:${pad(d.getMinutes())}${withSeconds ? `:${pad(d.getSeconds())}` : ""}`;
  const today = new Date();
  const days = Math.round(
    (new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime() -
      new Date(today.getFullYear(), today.getMonth(), today.getDate()).getTime()) /
      86_400_000,
  );
  if (days === 0) return `Today ${time}`;
  if (days === 1) return `Tomorrow ${time}`;
  if (days === -1) return `Yesterday ${time}`;
  const date = `${d.getDate()} ${MONTH[d.getMonth()]}`;
  if (d.getFullYear() !== today.getFullYear()) return `${date} ${d.getFullYear()} ${time}`;
  return `${DAY[d.getDay()]} ${date} ${time}`;
}

/** "in 5 min", "in 3 h", "2 days ago". */
export function relative(secs: number): string {
  const diff = secs - nowSecs();
  const abs = Math.abs(diff);
  const text =
    abs < 60 ? "less than a minute" : abs < 3600 ? `${Math.round(abs / 60)} min` : abs < 86_400 ? `${Math.round(abs / 3600)} h` : `${Math.round(abs / 86_400)} ${Math.round(abs / 86_400) === 1 ? "day" : "days"}`;
  return diff >= 0 ? `in ${text}` : `${text} ago`;
}

/** Minutes east of UTC at that moment (daylight saving included). */
export function offsetAt(secs: number): number {
  return -new Date(secs * 1000).getTimezoneOffset();
}
