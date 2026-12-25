// GitHub lookups: pull requests and checks are keyed by the branch name on the GitHub remote.
import type { Branch, BranchInfo, Checks, ForgeStatus, PullRequest } from "@/api";

/** A branch on the remote: its upstream, one with the same name when none is set, or itself. */
export function remoteOf(b: Branch, info: BranchInfo | null): Branch | undefined {
  if (b.kind === "remote") return b;
  return info?.branches.find((x) => x.kind === "remote" && (b.upstream ? x.name === b.upstream : x.branch === b.branch));
}

/** The local branch that a remote one is the other side of, by the same rule. */
export const localOf = (b: Branch, info: BranchInfo | null): Branch | undefined =>
  info?.branches.find((l) => l.kind === "local" && remoteOf(l, info)?.name === b.name);

export function remoteNameOf(b: Branch, info: BranchInfo | null, forge: ForgeStatus | null): string | null {
  const gh = forge?.repo?.remote ?? null;
  if (b.kind === "remote") return b.remote === gh ? b.branch : null;
  if (!gh) return null;
  if (b.upstream) return b.upstream.startsWith(`${gh}/`) ? b.upstream.slice(gh.length + 1) : null;
  // No upstream set: a remote branch with the same name is taken to be its counterpart.
  const same = `${gh}/${b.branch}`;
  return info?.branches.some((x) => x.kind === "remote" && x.name === same) ? b.branch : null;
}

export function prOf(b: Branch, info: BranchInfo | null, forge: ForgeStatus | null): PullRequest | undefined {
  const name = remoteNameOf(b, info, forge);
  return name ? forge?.prs.find((p) => p.head === name) : undefined;
}

export function checksOf(b: Branch, info: BranchInfo | null, forge: ForgeStatus | null): Checks | undefined {
  const name = remoteNameOf(b, info, forge);
  const c = name ? forge?.checks.find((x) => x.branch === name)?.checks : undefined;
  return c && c.state !== "none" ? c : undefined;
}
