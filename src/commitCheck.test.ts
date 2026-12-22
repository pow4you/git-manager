import { describe, expect, it } from "vitest";
import type { CommitReceipt } from "@/gateway/changes";
import { keysOf, leftToAsk } from "./commitCheck";

const clean: CommitReceipt = { author: null, lineEndings: [], whitespace: [], large: [], generated: [], caseOnly: [] };

describe("the commit check", () => {
  it("asks nothing when nothing is off", () => {
    expect(leftToAsk({ receipt: clean, protectedBranch: null }, new Set())).toBeNull();
  });

  it("does not ask twice about what was fine, and still asks about something new", () => {
    const check = {
      receipt: { ...clean, author: { name: "A", email: "a@example.com", expected: null }, generated: ["dist/a.js"] },
      protectedBranch: "main",
    };
    const fine = new Set(keysOf(check));
    expect(leftToAsk(check, fine)).toBeNull();
    const more = { ...check, receipt: { ...check.receipt, generated: ["dist/a.js", "dist/b.js"] } };
    expect(leftToAsk(more, fine)).toEqual({ receipt: { ...clean, generated: ["dist/b.js"] }, protectedBranch: null });
    const other = { ...check, receipt: { ...check.receipt, author: { name: "A", email: "b@example.com", expected: null } } };
    expect(leftToAsk(other, fine)?.receipt.author?.email).toBe("b@example.com");
  });
});
