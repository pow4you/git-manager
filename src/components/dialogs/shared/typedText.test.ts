import { describe, expect, it } from "vitest";
import { MAX_KEPT, remember } from "./typedText";

describe("remember", () => {
  it("keeps the text of each dialog and forgets it on null", () => {
    const two = remember(remember({}, "a", "one"), "b", "two");
    expect(two).toEqual({ a: "one", b: "two" });
    expect(remember(two, "a", null)).toEqual({ b: "two" });
  });

  it("drops the ones not written longest", () => {
    let all: Record<string, unknown> = {};
    for (let i = 0; i < MAX_KEPT; i++) all = remember(all, `k${i}`, i);
    all = remember(all, "k0", "again");
    all = remember(all, "new", "text");
    expect(Object.keys(all)).toHaveLength(MAX_KEPT);
    expect(all.k0).toBe("again");
    expect(all).not.toHaveProperty("k1");
  });
});
