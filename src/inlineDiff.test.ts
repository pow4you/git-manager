import { describe, expect, it } from "vitest";
import type { DiffLine } from "@/api";
import { changedWords, markRanges, pairRanges } from "./inlineDiff";

const line = (kind: DiffLine["kind"], text: string): DiffLine => ({ kind, text, oldNo: null, newNo: null, noNewline: false });

describe("pairRanges", () => {
  it("marks only the words that changed", () => {
    const old = '<form class="commit" @submit.prevent="plan.commit()">';
    const now = '<form class="commit" @submit.prevent="plan.commit(true)">';
    const r = pairRanges(old, now)!;
    expect(r.add.map(([s, e]) => now.slice(s, e)).join("")).toContain("true");
    expect(r.add.every(([s, e]) => e - s < 10)).toBe(true);
  });

  it("leaves lines that are too different alone", () => {
    expect(pairRanges("const a = 1;", "return items.map(fn);")).toBeNull();
  });

  it("leaves a short line and a much longer one that share a few words alone", () => {
    expect(pairRanges('"review": "Review changes...",', '"noPlan": "No split could be worked out. Opens the review sheet, where you cut the changes into commits.",')).toBeNull();
  });

  it("marks a changed value as one phrase", () => {
    const now = '"suggest": "Split into commits yourself...",';
    const r = pairRanges('"suggest": "Suggest split...",', now)!;
    expect(r.add.map(([s, e]) => now.slice(s, e))).toEqual(["Split into commits yourself"]);
  });

  it("leaves equal lines alone", () => {
    expect(pairRanges("same", "same")).toBeNull();
  });
});

describe("changedWords", () => {
  it("pairs removed lines with the added lines after them", () => {
    const map = changedWords([
      line(" ", "a"),
      line("-", "let count = 1;"),
      line("+", "let count = 2;"),
      line(" ", "b"),
    ]);
    expect([...map.keys()]).toEqual([1, 2]);
  });

  it("ignores a trailing carriage return", () => {
    const map = changedWords([line("-", "let x = 1;\r"), line("+", "let x = 1;")]);
    expect(map.size).toBe(0);
  });
});

describe("markRanges", () => {
  it("cuts tokens at range edges", () => {
    const out = markRanges([{ content: "abc" }, { content: "def" }], [[2, 4]]);
    expect(out.map((p) => [p.content, p.changed])).toEqual([
      ["ab", false],
      ["c", true],
      ["d", true],
      ["ef", false],
    ]);
  });
});
