// GitHub lookups: pull requests and checks are keyed by the branch name on the GitHub remote.
import type { Branch, BranchInfo, Checks, GithubStatus, PullRequest } from "@/api";

export function remoteNameOf(b: Branch, info: BranchInfo | null, github: GithubStatus | null): string | null {
  const gh = github?.repo?.remote ?? null;
  if (b.kind === "remote") return b.remote === gh ? b.branch : null;
  if (!gh) return null;
  if (b.upstream) return b.upstream.startsWith(`${gh}/`) ? b.upstream.slice(gh.length + 1) : null;
  // No upstream set: a remote branch with the same name is taken to be its counterpart.
  const same = `${gh}/${b.branch}`;
  return info?.branches.some((x) => x.kind === "remote" && x.name === same) ? b.branch : null;
}

export function prOf(b: Branch, info: BranchInfo | null, github: GithubStatus | null): PullRequest | undefined {
  const name = remoteNameOf(b, info, github);
  return name ? github?.prs.find((p) => p.head === name) : undefined;
}

export function checksOf(b: Branch, info: BranchInfo | null, github: GithubStatus | null): Checks | undefined {
  const name = remoteNameOf(b, info, github);
  const c = name ? github?.checks.find((x) => x.branch === name)?.checks : undefined;
  return c && c.state !== "none" ? c : undefined;
}
