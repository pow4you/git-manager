// Formatting shared by views and view-models: dates, and errors as shown. No IPC.
import { t } from "@/i18n";
import type { Target } from "@/gateway/branches";

/** The git command a deletion runs, shown before the user confirms. */
export function describeDeletion(x: Target): string {
  return x.kind === "remote" ? `git push ${x.remote} --delete ${x.branch}` : `git branch -D ${x.branch}`;
}

/** A commit's hash as shown: its first 7 characters. The only place that says how many. */
export const shortSha = (hash: string) => hash.slice(0, 7);

/**
 * How long ago, or how long until: "just now", "5 minutes ago", "2 years ago", "in 3 hours".
 * Always rounded down, so 100 minutes are 1 hour.
 */
export function relativeTime(unix: number): string {
  const diff = Date.now() / 1000 - unix;
  const future = diff < 0;
  const steps: [number, "second" | "minute" | "hour" | "day" | "month" | "year"][] = [
    [60, "second"],
    [60, "minute"],
    [24, "hour"],
    [30, "day"],
    [12, "month"],
    [Infinity, "year"],
  ];
  let value = Math.abs(diff);
  for (const [size, unit] of steps) {
    if (value < size) {
      const n = Math.floor(value);
      if (unit === "second") return t(future ? "time.underMinute" : "time.justNow");
      return t(future ? `time.unitsIn.${unit}` : `time.unitsAgo.${unit}`, n);
    }
    value /= size;
  }
  return "";
}

// Dates and times are written as the computer's language writes them. The words
// around them ("Today", "ago") are the app's.

/** A full date and time, e.g. "Tue, Dec 8, 2026, 23:42". */
export function formatDate(unix: number, withSeconds = false): string {
  return new Date(unix * 1000).toLocaleString(undefined, {
    weekday: "short",
    year: "numeric",
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
    second: withSeconds ? "2-digit" : undefined,
  });
}

/** Like `formatDate`, with the days next to now by name: "Today 14:30", "Tomorrow 09:00". */
export function formatWhen(unix: number, withSeconds = false): string {
  const d = new Date(unix * 1000);
  const today = new Date();
  const days = Math.round(
    (new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime() -
      new Date(today.getFullYear(), today.getMonth(), today.getDate()).getTime()) /
      86_400_000,
  );
  if (Math.abs(days) > 1) return formatDate(unix, withSeconds);
  const time = d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit", second: withSeconds ? "2-digit" : undefined });
  return t(days === 0 ? "time.today" : days === 1 ? "time.tomorrow" : "time.yesterday", { time });
}

/** A day without its time, e.g. "Tuesday, December 8, 2026". */
export const formatDay = (unix: number) => new Date(unix * 1000).toLocaleDateString(undefined, { dateStyle: "full" });

/** Only the time, e.g. "23:42". */
export const formatTime = (unix: number) => new Date(unix * 1000).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });

/** The same date and time in figures only, for the graph's narrow date column. */
export function shortDateTime(unix: number): string {
  return new Date(unix * 1000).toLocaleString(undefined, { dateStyle: "short", timeStyle: "short" });
}

/** The short name of a weekday (0 is Sunday, like Date.getDay()), as the dates have it. */
export function weekdayName(day: number): string {
  // 4 January 1970 was a Sunday.
  return new Date(1970, 0, 4 + day).toLocaleDateString(undefined, { weekday: "short" });
}

/** The start of the error of a request whose account has no stored sign-in (`auth::NOT_SIGNED_IN`). */
export const NOT_SIGNED_IN = "not-signed-in: ";

/** Whether `err` says the account is not signed in; Sign in is offered next to it. */
export const notSignedIn = (err: string | null | undefined) => !!err?.startsWith(NOT_SIGNED_IN);

/** The start of the line naming a lock file a git program that stopped left behind (`git::LOCKED`). */
export const LOCKED = "locked: ";

/** The lock file `err` names as left behind; Remove lock file is offered next to it. */
export const lockedFile = (err: string | null | undefined) =>
  err?.split("\n").find((l) => l.startsWith(LOCKED))?.slice(LOCKED.length).trim() || null;

/** An error as shown: without the marker of a missing sign-in (which may follow an account's
 * name), and without the line naming a lock file left behind (shown by RemoveLockButton). */
export const shownError = (err: string) =>
  err
    .replace(NOT_SIGNED_IN, "")
    .split("\n")
    .filter((l) => !l.startsWith(LOCKED))
    .join("\n");

/** Why a sign-in failed (`accounts::problem`): `cancelled` is no error. */
export const LOGIN_PROBLEMS = ["no-way", "expired", "declined", "offline", "bad-token", "not-kept", "cancelled", "other"] as const;
export type LoginCode = (typeof LOGIN_PROBLEMS)[number];

/** The code and details of a sign-in's error; anything unknown is `other`, with its whole text. */
export function loginProblem(e: unknown): { code: LoginCode; details: string } {
  const text = errorText(e);
  const [, found, details] = text.match(/^login-([a-z-]+): ([\s\S]*)$/) ?? [];
  const code = LOGIN_PROBLEMS.find((c) => c === found);
  return code ? { code, details } : { code: "other", details: text };
}

export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}
