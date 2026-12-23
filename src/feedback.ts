// What a feedback report says, as the Markdown body of a GitHub issue, and the browser address
// that opens a prefilled issue when no GitHub account is set up. Pure, so it is easy to test.
import type { Crash, ReportContext } from "./api";

/** Where reports go; the backend files issues on the same repository (feedback.rs). */
export const ISSUES_URL = "https://github.com/pow4you/git-manager/issues";

/** GitHub refuses issue bodies longer than 65 536 characters (feedback.rs BODY_MAX). */
export const BODY_MAX = 65_000;

/** Browsers and GitHub cut addresses past roughly 8 000 characters. */
export const URL_MAX = 7_500;

export type ReportKind = "bug" | "idea" | "crash";

/** An error the app ran into this session. */
export interface RecentError {
  /** When, in ms. */
  at: number;
  message: string;
  /** "uncaught": an exception nothing handled; "shown": a message in the error bar. */
  source: "uncaught" | "shown";
}

export interface ReportParts {
  kind: ReportKind;
  description: string;
  /** Left out when not ticked. */
  context?: Omit<ReportContext, "log"> | null;
  errors?: RecentError[];
  crashes?: Crash[];
  /** The end of the log, already masked; empty or missing when not ticked. */
  log?: string;
}

const KIND_TITLES: Record<ReportKind, string> = { bug: "Bug", idea: "Idea", crash: "Crash" };

/** A fenced block that a backtick run inside `text` cannot close. */
function fence(text: string, lang = ""): string {
  const longest = Math.max(2, ...(text.match(/`+/g) ?? []).map((m) => m.length));
  const f = "`".repeat(longest + 1);
  return `${f}${lang}\n${text.trimEnd()}\n${f}`;
}

/** The issue body: the user's words first, then what they chose to attach. */
export function reportBody(p: ReportParts): string {
  const out: string[] = [p.description.trim() || "_No description._", "", "---", `**Kind:** ${KIND_TITLES[p.kind]}`];
  if (p.context)
    out.push("", "### System", `- Git Manager ${p.context.version}`, `- ${p.context.os}`, `- git ${p.context.gitVersion}`);
  for (const c of p.crashes ?? [])
    out.push(
      "",
      `### Crash at ${c.at}`,
      `Git Manager ${c.version} on ${c.os}, thread \`${c.thread}\` at \`${c.location}\``,
      "",
      fence(c.message),
      ...(c.backtrace.trim() ? ["", "<details><summary>Backtrace</summary>", "", fence(c.backtrace), "", "</details>"] : []),
    );
  if (p.errors?.length)
    out.push(
      "",
      "### Recent errors",
      fence(p.errors.map((e) => `${new Date(e.at).toISOString()} ${e.source}: ${e.message}`).join("\n")),
    );
  if (p.log?.trim()) {
    const lines = p.log.trimEnd().split("\n").length;
    out.push("", `<details><summary>Log (last ${lines} lines)</summary>`, "", fence(p.log), "", "</details>");
  }
  out.push("", "_Sent from Git Manager's feedback form._");
  return out.join("\n");
}

/** A thrown value as text: its message, then the calls that led to it. */
export function errorTrace(thrown: unknown): string {
  if (!(thrown instanceof Error)) return String(thrown);
  const text = String(thrown);
  // WebView2's stack starts with the message; WebKit's (macOS, Linux) has only the calls.
  const stack = thrown.stack?.trimEnd() ?? "";
  if (!stack) return text;
  return stack.includes(thrown.message) ? stack : `${text}\n${stack}`;
}

/** The issue title, with the kind in front so reports are easy to sort. */
export function reportTitle(kind: ReportKind, title: string): string {
  return `${KIND_TITLES[kind]}: ${title.trim()}`;
}

/**
 * The address of a new issue with title and body filled in. When the body makes it too long, the
 * body is left as `placeholder` (the caller puts the report on the clipboard instead).
 */
export function issueUrl(title: string, body: string, placeholder: string): { url: string; fits: boolean } {
  const build = (b: string) => `${ISSUES_URL}/new?${new URLSearchParams({ title, body: b }).toString()}`;
  const url = build(body);
  return url.length <= URL_MAX ? { url, fits: true } : { url: build(placeholder), fits: false };
}
