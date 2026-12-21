import { describe, expect, it } from "vitest";
import { freeName } from "./branchNames";

describe("freeName", () => {
  it("keeps a name nobody has", () => {
    expect(freeName("feat/search", ["feat/find", "main"])).toBe("feat/search");
  });

  it("counts up past names that are taken, in any case", () => {
    expect(freeName("feat/search", ["Feat/Search", "feat/search-2"])).toBe("feat/search-3");
  });

  it("does not take the name of a folder of branches", () => {
    expect(freeName("feat", ["feat/search"])).toBe("feat-2");
    expect(freeName("feat", ["feature/search"])).toBe("feat");
  });
});
