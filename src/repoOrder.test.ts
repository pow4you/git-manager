import { describe, expect, it } from "vitest";
import { sortRepos } from "./repoOrder";

const repo = (name: string) => ({ name, path: `C:/${name}` });

describe("sortRepos", () => {
  const edited: Record<string, number | null> = { old: 10, fresh: 30, starred: 5, empty: null };
  const sorted = (favourites: string[], names: string[]) =>
    sortRepos(names.map(repo), (r) => favourites.includes(r.name), (r) => edited[r.name]).map((r) => r.name);

  it("puts the last changed first", () => {
    expect(sorted([], ["old", "starred", "fresh"])).toEqual(["fresh", "old", "starred"]);
  });

  it("puts favourites before the others, each group by its last change", () => {
    expect(sorted(["starred", "old"], ["starred", "fresh", "old"])).toEqual(["old", "starred", "fresh"]);
  });

  it("puts repositories without a known change last, by name", () => {
    expect(sorted([], ["unknown", "empty", "old"])).toEqual(["old", "empty", "unknown"]);
  });
});
