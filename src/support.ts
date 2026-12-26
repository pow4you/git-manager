// The mentions of Git Manager people can turn on (Settings, General, Support Git Manager): a line
// with the logo for requests and releases, and one of plain text for commits, which show no pictures.
const HOME = "https://github.com/pow4you/git-manager";
// At a tag, so that the address stays right when the icons move.
const LOGO = "https://raw.githubusercontent.com/pow4you/git-manager/v1.0.0/src-tauri/icons/128x128.png";

export const REQUEST_LINE = `<img src="${LOGO}" height="20" align="absmiddle" alt=""> Created in [Git Manager](${HOME})`;
/** A trailer, like `Co-Authored-By`. */
export const COMMIT_LINE = `Created-in: Git Manager (${HOME})`;

/** The text of a request or a release with the line at its end, once. */
export const withRequestLine = (text: string): string => (text.includes(REQUEST_LINE) ? text : [text.trimEnd(), REQUEST_LINE].filter(Boolean).join("\n\n"));

/** A commit message with the line at its end, once; it joins the trailers that are there. */
export function withCommitLine(message: string): string {
  const text = message.trimEnd();
  if (text.split("\n").includes(COMMIT_LINE)) return message;
  const parts = text.split(/\n\s*\n/);
  // The summary is never a trailer, though "fix: this" looks like one.
  const trailers = parts.length > 1 && parts[parts.length - 1].split("\n").every((l) => /^[A-Za-z][\w-]*: \S/.test(l));
  return `${text}${trailers ? "\n" : "\n\n"}${COMMIT_LINE}`;
}
