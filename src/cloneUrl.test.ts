import { describe, expect, it } from "vitest";
import { cloneUrlFor } from "./cloneUrl";

describe("clone URL for what was pasted", () => {
  it("resolves GitHub page addresses", () => {
    const repo = "https://github.com/pow4you/git-manager.git";
    for (const pasted of [
      "https://github.com/pow4you/git-manager",
      "https://github.com/pow4you/git-manager/",
      "  https://github.com/pow4you/git-manager.git ",
      "https://www.github.com/pow4you/git-manager",
      "http://github.com/pow4you/git-manager",
      "github.com/pow4you/git-manager",
      "https://github.com/pow4you/git-manager/tree/main/src-tauri",
      "https://github.com/pow4you/git-manager/blob/main/README.md#usage",
      "https://github.com/pow4you/git-manager/pull/16",
      "https://github.com/pow4you/git-manager?tab=readme-ov-file",
      "pow4you/git-manager",
    ]) {
      expect(cloneUrlFor(pasted), pasted).toBe(repo);
    }
  });

  it("resolves GitLab page addresses, with subgroups", () => {
    expect(cloneUrlFor("https://gitlab.com/group/sub/proj/-/tree/main/docs")).toBe("https://gitlab.com/group/sub/proj.git");
    expect(cloneUrlFor("gitlab.com/group/proj")).toBe("https://gitlab.com/group/proj.git");
  });

  it("leaves anything else as typed", () => {
    for (const u of [
      "git@github.com:pow4you/git-manager.git",
      "ssh://git@github.com/pow4you/git-manager.git",
      "https://codeberg.org/owner/name",
      "https://git.example.com/team/repo.git",
      "https://github.com/pow4you",
      "C:\\Projects\\repo",
      "../local/repo",
      "",
    ]) {
      expect(cloneUrlFor(u), u).toBe(u);
    }
  });
});
