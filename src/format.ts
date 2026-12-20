// Formatting shared by views and view-models: dates, and errors as shown. No IPC.
import { t } from "@/i18n";
import type { Target } from "@/gateway/branches";

/** The git command a deletion runs, shown before the user confirms. */
export function describeDeletion(x: Target): string {
  return x.kind === "remote" ? `git push ${x.remote} --delete ${x.branch}` : `git branch -D ${x.branch}`;
}

/** "just now", "5 minutes ago", "2 years ago". */
export function relativeTime(unix: number): string {
  const s = Math.max(0, Date.now() / 1000 - unix);
  const steps: [number, "second" | "minute" | "hour" | "day" | "month" | "year"][] = [
    [60, "second"],
    [60, "minute"],
    [24, "hour"],
    [30, "day"],
    [12, "month"],
    [Infinity, "year"],
  ];
  let value = s;
  for (const [size, unit] of steps) {
    if (value < size) {
      const n = Math.floor(value);
      if (unit === "second") return t("time.justNow");
      return t(`time.unitsAgo.${unit}`, n);
    }
    value /= size;
  }
  return "";
}

/** Date and time in the locale's short form, for the graph's date column. */
export function shortDateTime(unix: number): string {
  return new Date(unix * 1000).toLocaleString(undefined, { dateStyle: "short", timeStyle: "short" });
}

export function formatDate(unix: number): string {
  return new Date(unix * 1000).toLocaleString(undefined, {
    year: "numeric",
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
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

export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}
