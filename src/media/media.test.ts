import { describe, expect, it } from "vitest";
import { documentKind, hasLines, mediaKind, mimeType } from "./kinds";
import { soundDiff } from "./soundDiff";

describe("what a file is shown as", () => {
  it("goes by the ending, in any case", () => {
    expect(["a/B.PNG", "x.wav", "x.mp4", "x.pdf", "README.md", "x.ts", "Makefile", ".png/x"].map(mediaKind)).toEqual(["image", "audio", "video", "pdf", "document", null, null, null]);
    expect(mimeType("logo.svg")).toBe("image/svg+xml");
  });
  it("keeps the lines of files that are text", () => {
    expect(["a.svg", "a.md", "a.ipynb", "a.png", "a.docx"].map(hasLines)).toEqual([true, true, true, false, false]);
    expect(["a.md", "a.ipynb", "a.docx", "a.xlsx"].map(documentKind)).toEqual(["markdown", "notebook", "word", "sheet"]);
  });
});

describe("where two sounds differ", () => {
  const tone = (seconds: number) => Float32Array.from({ length: seconds * 1000 }, (_, i) => Math.sin(i / 5));
  it("finds nothing in the same sound", () => {
    expect(soundDiff(tone(2), tone(2), 1000)).toEqual([]);
  });
  it("joins what lies next to each other, and counts what only one has", () => {
    const changed = tone(3);
    changed.fill(0, 500, 1000);
    expect(soundDiff(tone(2), changed, 1000)).toEqual([{ from: 0.5, to: 1 }, { from: 2, to: 3 }]);
  });
});
