import { describe, expect, it } from "vitest";
import { COMMIT_LINE, REQUEST_LINE, withCommitLine, withRequestLine } from "./support";

describe("the line in a commit", () => {
  it("comes last, after an empty line", () => {
    expect(withCommitLine("Add a footer")).toBe(`Add a footer\n\n${COMMIT_LINE}`);
    expect(withCommitLine("fix: a footer")).toBe(`fix: a footer\n\n${COMMIT_LINE}`);
    expect(withCommitLine("Add a footer\n\nIt was missing.\n")).toBe(`Add a footer\n\nIt was missing.\n\n${COMMIT_LINE}`);
  });
  it("joins the trailers that are there, so git reads them all", () => {
    expect(withCommitLine("Add\n\nWhy.\n\nCo-Authored-By: A <a@b.c>")).toBe(`Add\n\nWhy.\n\nCo-Authored-By: A <a@b.c>\n${COMMIT_LINE}`);
  });
  it("is never there twice", () => {
    const once = withCommitLine("Add\n\nWhy.");
    expect(withCommitLine(once)).toBe(once);
  });
});

describe("the line in a request or a release", () => {
  it("comes last, once, also in an empty text", () => {
    expect(withRequestLine("")).toBe(REQUEST_LINE);
    const once = withRequestLine("- One\n- Two\n");
    expect(once).toBe(`- One\n- Two\n\n${REQUEST_LINE}`);
    expect(withRequestLine(once)).toBe(once);
  });
});
