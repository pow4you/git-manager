import type { MessageKey } from "./i18n";
import { t } from "./i18n";
import { notSignedIn, shownError } from "./format";

// What an error bar says: one short line on what is wrong, one on what to do, and what git or the
// server printed under Details. Known problems are told by their words, which only picks what is
// shown: git answers the app in English, and an error that is not known shows its own first line.

/** Where a button next to the problem leads. */
export type Way = "changes" | "accounts";

export interface Problem {
  title: string;
  todo: string | null;
  /** The whole text, when the title is not all of it. */
  details: string | null;
  way: Way | null;
  /** Everything was put back after it (`reshape::PUT_BACK`). */
  putBack: boolean;
}

/** The last line of an error after which everything was put back. */
const PUT_BACK = "put-back";

/** git's and this app's ways of saying that uncommitted changes are in the way. */
const DIRTY = /uncommitted changes|commit your changes or stash them|would be overwritten|unstaged changes|local changes/i;
export const isDirtyError = (text: string) => DIRTY.test(text);

type Known = "changes" | "signIn" | "offline" | "behind" | "refused" | "notFound" | "identity" | "disk" | "denied" | "hook";

/** The first that fits counts. */
const KNOWN: { id: Known; says: RegExp; way?: Way }[] = [
  { id: "disk", says: /no space left on device|not enough space on the disk/i },
  { id: "signIn", says: /authentication failed|could not read (username|password)|permission denied \(publickey|did not accept the sign-in|invalid username or (password|token)/i, way: "accounts" },
  { id: "offline", says: /could not resolve host|failed to connect|couldn't connect|network is unreachable|connection (timed out|refused|reset)|operation timed out/i },
  { id: "refused", says: /protected branch|pre-receive hook declined|\[remote rejected\]/i },
  { id: "behind", says: /non-fast-forward|\(fetch first\)|\(stale info\)/i },
  { id: "notFound", says: /repository not found|repository '[^']*' not found|does not appear to be a git repository/i },
  { id: "identity", says: /please tell me who you are|unable to auto-detect email address/i, way: "accounts" },
  { id: "hook", says: /hook (declined|failed)|hook exited with/i },
  { id: "changes", says: DIRTY, way: "changes" },
  { id: "denied", says: /permission denied|operation not permitted|access is denied/i },
];

/** Longer than this is no line to read at a glance. */
const SHORT = 180;

/** The first line that says something, without git's "error:" and "fatal:". */
function firstLine(text: string): string {
  const lines = text.split("\n").map((l) => l.trim()).filter(Boolean);
  const line = lines.find((l) => /^(error|fatal): /.test(l)) ?? lines[0] ?? "";
  return line.replace(/^(error|fatal): /, "").replace(/:$/, "");
}

export function explain(error: string): Problem {
  const lines = error.trimEnd().split("\n");
  const putBack = lines[lines.length - 1] === PUT_BACK;
  const text = shownError(putBack ? lines.slice(0, -1).join("\n") : error).trim();
  const oneLine = !text.includes("\n") && text.length <= SHORT;
  // The app's own sentences already say what to do, and name branches and files.
  const own = oneLine && !/^(error|fatal|remote|ssh): /.test(text);
  const known = KNOWN.find((k) => k.says.test(text));
  const way = notSignedIn(error) ? "accounts" : (known?.way ?? null);
  if (own || !known) {
    const title = oneLine ? firstLine(text) : cut(firstLine(text));
    return { title, todo: null, details: oneLine ? null : text, way, putBack };
  }
  const say = (part: "title" | "todo") => t(`problems.${known.id}.${part}` as MessageKey);
  return { title: say("title"), todo: say("todo"), details: text, way, putBack };
}

const cut = (line: string) => (line.length <= SHORT ? line : `${line.slice(0, SHORT).replace(/\s+\S*$/, "")}…`);
