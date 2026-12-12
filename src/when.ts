// Local date and time helpers for the queue and the redate dialog. Times are Unix seconds.
import { t } from "@/i18n";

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

/** Names of the days in the messages, indexed like Date.getDay(). */
export const DAYS = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"] as const;
const MONTHS = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"] as const;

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
  if (days === 0) return t("time.today", { time });
  if (days === 1) return t("time.tomorrow", { time });
  if (days === -1) return t("time.yesterday", { time });
  const date = t("time.date", { day: d.getDate(), month: t(`time.monthNames.${MONTHS[d.getMonth()]}`) });
  if (d.getFullYear() !== today.getFullYear()) return t("time.yearDate", { date, year: d.getFullYear(), time });
  return t("time.weekdayDate", { weekday: t(`time.dayNames.${DAYS[d.getDay()]}`), date, time });
}

/** "in 5 min", "in 3 h", "2 days ago". */
export function relative(secs: number): string {
  const diff = secs - nowSecs();
  const abs = Math.abs(diff);
  const days = Math.round(abs / 86_400);
  const text =
    abs < 60
      ? t("time.lessThanMinute")
      : abs < 3600
        ? t("time.minutes", { n: Math.round(abs / 60) })
        : abs < 86_400
          ? t("time.hours", { n: Math.round(abs / 3600) })
          : t("time.days", days);
  return diff >= 0 ? t("time.in", { text }) : t("time.ago", { text });
}

/** Minutes east of UTC at that moment (daylight saving included). */
export function offsetAt(secs: number): number {
  return -new Date(secs * 1000).getTimezoneOffset();
}
