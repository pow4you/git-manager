import { expect, it } from "vitest";
import { colourLines, patchesLines, patchLines } from "./codeLines";
import { languageFor, openingLine, tokenize } from "./highlight";
import { changedWords } from "./inlineDiff";

const PATCH = `diff --git a/src/a.ts b/src/a.ts
index 1..2 100644
--- a/src/a.ts
+++ b/src/a.ts
@@ -10,3 +10,3 @@ function f() {
 const a = 1;
--- old
+const b = 2;
 }
diff --git a/b.rs b/b.rs
--- a/b.rs
+++ b/b.rs
@@ -1 +1,2 @@
 fn main() {}
+// end
`;

it("reads the files and line numbers of a patch", () => {
  const all = patchLines(PATCH);
  expect(all.slice(4, 9)).toEqual([
    { kind: null, text: "@@ -10,3 +10,3 @@ function f() {" },
    { kind: " ", text: "const a = 1;", oldNo: 10, newNo: 10, path: "src/a.ts" },
    { kind: "-", text: "-- old", oldNo: 11, path: "src/a.ts" },
    { kind: "+", text: "const b = 2;", newNo: 11, path: "src/a.ts" },
    { kind: " ", text: "}", oldNo: 12, newNo: 12, path: "src/a.ts" },
  ]);
  expect(all[all.length - 1]).toEqual({ kind: "+", text: "// end", newNo: 2, path: "b.rs" });
});

it("reads the difference between two patches, and marks the words that differ", () => {
  const all = patchesLines("@@ src/s.ts: function f(\n   const w = 1;\n-+  return w.length;\n++  return w.size;\n");
  expect(all[1]).toMatchObject({ kind: " ", text: " const w = 1;", path: "src/s.ts" });
  expect(all[2]).toMatchObject({ kind: "-", sign: "-+", text: "  return w.length;" });
  expect([...changedWords(all.map((l) => ({ kind: l.kind ?? "", text: l.text }))).keys()]).toEqual([2, 3]);
  expect(patchesLines("  ## Commit message ##\n-    Old text")[1]).toEqual({ kind: "-", text: "    Old text" });
});

it("colours both sides of a patch in several files, and leaves its heads plain", async () => {
  const colours = await colourLines(patchLines(PATCH));
  expect([...colours.keys()].sort((a, b) => a - b)).toEqual([5, 6, 7, 8, 13, 14]);
  expect(colours.get(7)!.length).toBeGreaterThan(2);
});

it("colours the inside of a .vue block from the middle of the file", async () => {
  expect(openingLine(["const a = 1;"], "vue")).toBe('<script lang="ts">');
  expect(openingLine(['  <p v-if="a">'], "vue")).toBe("<template>");
  expect(openingLine(["  color: red;"], "vue")).toBe("<style>");
  expect(openingLine(["const a = 1;", "</script>", "", "<template>"], "vue")).toBe('<script lang="ts">');
  const found = await tokenize(["const a = 1;"], "vue");
  expect(found!.lines).toHaveLength(1);
  expect(found!.lines[0].length).toBeGreaterThan(2);
});

it.each(["a.go", "a.java", "a.c", "a.cpp", "a.cs", "a.kt", "a.swift", "a.php", "a.rb", "a.sql", "a.xml", "a.lua", "a.dart", "a.svelte", "a.astro", "a.less", "Dockerfile", "a.ini", "a.ps1", "a.graphql", "Makefile", "tsconfig.json", "a.ex", "a.tf", "a.proto", "a.bat", "Cargo.lock"])(
  "has a grammar for %s",
  async (path) => expect((await tokenize(['x = "text" # 1'], languageFor(path)))?.lines).toHaveLength(1),
);

it("pairs a changed line with the most alike one, not the first", () => {
  const at = [
    { kind: "-", text: "/// The sign-in's chime and the beeps of a progress bar" },
    { kind: "+", text: "/// Which of these were picked by hand" },
    { kind: "+", text: "pub own_display: Vec<String>," },
    { kind: "+", text: "/// The sign-in's chime and the keys of a progress bar" },
  ];
  expect([...changedWords(at).keys()]).toEqual([0, 3]);
});
