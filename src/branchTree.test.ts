import { describe, expect, it } from "vitest";
import { nameInFolder } from "./branchTree";

describe("nameInFolder", () => {
  it("puts the branch's last name part under the folder", () => {
    expect(nameInFolder("M25", "claude")).toBe("claude/M25");
    expect(nameInFolder("feat/login", "claude/wip")).toBe("claude/wip/login");
  });

  it("moves a branch to the top level", () => {
    expect(nameInFolder("claude/M25", "")).toBe("M25");
  });
});
