// What the clone dialog clones for what was pasted: the address of a repository's page on
// GitHub or GitLab (any page of it: a folder, a file, its pull requests), `github.com/owner/name`
// without https://, or just `owner/name`, all become the clone URL GitHub's and GitLab's own
// Code button gives. Anything else (ssh, other hosts, a URL that already ends in .git) is cloned
// as it was typed.

/** Hosts whose page addresses are known: GitHub's are `owner/name/…`, GitLab's `group/…/name/-/…`. */
const HOSTS: Record<string, "github" | "gitlab"> = { "github.com": "github", "gitlab.com": "gitlab" };

/** `owner/name` alone: GitHub's own short form. */
const SHORT = /^[\w.-]+\/[\w.-]+$/;

/** The clone URL for `input`; `input` (trimmed) when it is not a known page address. */
export function cloneUrlFor(input: string): string {
  const text = input.trim();
  if (SHORT.test(text) && !text.startsWith(".")) return `https://github.com/${text.replace(/\.git$/, "")}.git`;
  const m = /^(?:https?:\/\/)?(?:www\.)?([^/?#@:]+)(\/[^?#]*)?/i.exec(text);
  if (!m) return text;
  const host = m[1].toLowerCase();
  const kind = HOSTS[host];
  // A scheme other than http(s) (ssh://, file://) or an unknown host stays as typed.
  if (!kind || (/^[a-z+]+:\/\//i.test(text) && !/^https?:\/\//i.test(text))) return text;
  const parts = (m[2] ?? "").split("/").filter(Boolean);
  let path: string[];
  if (kind === "github") path = parts.slice(0, 2);
  else {
    const dash = parts.indexOf("-");
    path = dash === -1 ? parts : parts.slice(0, dash);
  }
  if (path.length < 2) return text;
  return `https://${host}/${path.join("/").replace(/\.git$/, "")}.git`;
}
