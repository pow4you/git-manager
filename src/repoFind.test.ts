import { expect, it } from "vitest";
import type { RepoDetails } from "@/gateway/repositories";
import { findRepos } from "./repoFind";

const app = { path: "C:\\work\\app", name: "app" };
const site = { path: "C:\\work\\site", name: "site" };
const wt = (name: string, branch: string | null) => ({ path: `C:/work/${name}`, name, branch });
const details = { [app.path]: { worktrees: [wt("app-login", "feat/login"), wt("app-old", null)] } as RepoDetails };
const find = (q: string, list = [site, app], d: Record<string, RepoDetails> = details) =>
  findRepos(q, list, d, () => 0).map((r) => [r.repo.name, ...r.worktrees.map((w) => w.worktree.name)]);

it("keeps the order and puts worktrees under their repository", () => {
  expect(find("")).toEqual([["site"], ["app", "app-login", "app-old"]]);
});

it("finds a repository by a worktree's folder or branch", () => {
  expect(find("feat/login")).toEqual([["app", "app-login"]]);
  expect(find("site")).toEqual([["site"]]);
});

it("leaves out a worktree that is in the list itself, and copes with details without any", () => {
  expect(find("", [app, { path: "c:\\work\\app-login", name: "app-login" }])).toEqual([["app", "app-old"], ["app-login"]]);
  expect(find("", [app], { [app.path]: {} as RepoDetails })).toEqual([["app"]]);
});
