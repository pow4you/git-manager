import { describe, expect, it } from "vitest";
import { COLUMN_DEFAULTS, columnsThatFit } from "./graphColumns";

describe("the graph's columns in a narrow pane", () => {
  it("shows all of them where there is room", () => {
    expect(columnsThatFit(COLUMN_DEFAULTS, 1, 620)).toEqual(["author", "sha", "date"]);
  });
  it("lets the hash go first, then the author, then the date", () => {
    expect(columnsThatFit(COLUMN_DEFAULTS, 1, 600)).toEqual(["author", "date"]);
    expect(columnsThatFit(COLUMN_DEFAULTS, 1, 410)).toEqual(["date"]);
    expect(columnsThatFit(COLUMN_DEFAULTS, 1, 300)).toEqual([]);
  });
  it("needs more room for larger text", () => {
    expect(columnsThatFit(COLUMN_DEFAULTS, 1.5, 620)).toEqual(["date"]);
  });
});
