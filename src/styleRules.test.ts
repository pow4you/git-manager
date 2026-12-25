// @ts-expect-error type error without @types/node package
import { readFileSync } from "node:fs";
import { compile } from "tailwindcss";
import { describe, expect, it } from "vitest";

/**
 * Rules for how the app is styled, checked over every source file (M36):
 * - Motion takes one of four durations: 111, 333, 666 or 1333 ms. In CSS through --dur-fast, --dur,
 *   --dur-slow and --dur-loop (or the same numbers written out), in classes as duration-111 and so on.
 * - A class name that a stylesheet styles is never also a Tailwind class. Tailwind writes a class
 *   for every class-like word it finds in src/, so a legacy `.collapse` or `.fixed` would suddenly
 *   get visibility: collapse or position: fixed as well.
 * - A size on the scale is written as its token class, not spelled out (decided 2026-12-19): `p-3`,
 *   not `p-[0.1875rem]`; `text-12`, not `text-[0.75rem]`; `rounded-8`, not `rounded-[0.5rem]`. A
 *   spelled-out value would stay put when the token changes. Arbitrary values remain for one-off
 *   layout sizes, breakpoints and grid templates. The named heights (pill, fold, row, tool, ...)
 *   are not checked: they carry a meaning, and a 14 px checkbox is not a fold chevron.
 */

const STEPS = new Set(["111ms", "333ms", "666ms", "1333ms", "1.333s", "0s", "0ms"]);
const CLASS_STEPS = new Set(["111", "333", "666", "1333"]);

// Vitest hands .css imports back empty (even ?raw), so stylesheets are read from disk.
const css = Object.fromEntries(
  Object.keys(import.meta.glob("./**/*.css")).map((file) => [file, readFileSync(new URL(file, import.meta.url), "utf8") as string]),
);
const vue = import.meta.glob<string>(["./**/*.vue"], { query: "?raw", import: "default", eager: true });
const ts = import.meta.glob<string>(["./**/*.ts", "!./**/*.test.ts", "!./dev/**"], { query: "?raw", import: "default", eager: true });

/** The CSS of a file: a stylesheet whole, a component's <style> blocks. */
function styleOf(file: string, text: string): string {
  if (file.endsWith(".css")) return text;
  return [...text.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)].map((m) => m[1]).join("\n");
}

/** Removes `@media (prefers-reduced-motion: reduce) { ... }`, the one place that switches motion off. */
function withoutReducedMotion(text: string): string {
  let out = text;
  for (;;) {
    const start = out.search(/@media\s*\(prefers-reduced-motion:\s*reduce\)\s*\{/);
    if (start < 0) return out;
    let depth = 0;
    let end = out.indexOf("{", start);
    for (; end < out.length; end++) {
      if (out[end] === "{") depth++;
      else if (out[end] === "}" && --depth === 0) break;
    }
    out = out.slice(0, start) + out.slice(end + 1);
  }
}

/** Time values in CSS (150ms, 0.9s), without comments. */
function timesIn(text: string): string[] {
  const plain = withoutReducedMotion(text.replace(/\/\*[\s\S]*?\*\//g, ""));
  return [...plain.matchAll(/(?<![\w.-])(\d*\.?\d+)(ms|s)\b/g)].map((m) => m[0]);
}

/** Tailwind duration and delay classes, and arbitrary ones that would get around the steps. */
function classTimesIn(text: string): string[] {
  return [...text.matchAll(/(?<![\w-])(duration|delay)-(\[[^\]]*\]|\([^)]*\)|\d+)/g)].map((m) => m[0]);
}

/** Class names in the selectors of some CSS (not in declarations, keyframes or comments). */
function classSelectorsIn(text: string): Set<string> {
  const plain = text.replace(/\/\*[\s\S]*?\*\//g, "").replace(/@keyframes[^{]*\{(?:[^{}]*\{[^{}]*\})*[^{}]*\}/g, "");
  const names = new Set<string>();
  for (const m of plain.matchAll(/([^{};]+)\{/g)) {
    if (m[1].trim().startsWith("@")) continue;
    for (const c of m[1].matchAll(/\.(-?[A-Za-z_][\w-]*)/g)) names.add(c[1]);
  }
  return names;
}

/** `--name: value;` declarations of the first block in some CSS (`:root`, the light theme); a size that follows the text size is given as it is at the normal one. */
function rootTokens(text: string): Map<string, string> {
  const root = text.match(/:root[^{]*\{([\s\S]*?)\n\}/)?.[1] ?? "";
  return new Map([...root.matchAll(/--([\w-]+):\s*([^;]+);/g)].map((m) => [m[1], m[2].trim().replace(/^calc\(([\d.]+rem) \* var\(--text-scale\)\)$/, "$1")]));
}

const SPACING_UTILS =
  "p|px|py|pt|pr|pb|pl|ps|pe|m|mx|my|mt|mr|mb|ml|ms|me|gap|gap-x|gap-y|space-x|space-y|inset|inset-x|inset-y|top|right|bottom|left|start|end|w|h|size|min-w|min-h|max-w|max-h|translate-x|translate-y|basis|indent|scroll-m|scroll-p";

/** Arbitrary lengths that equal a numbered token, as `[class, the token class to use]`. */
function scaleHitsIn(text: string, scale: { spacing: Map<string, string>; text: Map<string, string>; radius: Map<string, string> }): [string, string][] {
  const pattern = new RegExp(`(?<![\\w\\[\\]-])(-?)(${SPACING_UTILS}|text|rounded(?:-[trblse]{1,2})?)-\\[(-?)([\\d.]+rem)\\]`, "g");
  const hits: [string, string][] = [];
  for (const m of text.matchAll(pattern)) {
    const [cls, sign, util, innerSign, value] = m;
    const table = util === "text" ? scale.text : util.startsWith("rounded") ? scale.radius : scale.spacing;
    const name = table.get(value);
    if (name) hits.push([cls, `${sign || innerSign}${util}-${name}`]);
  }
  return hits;
}

/** The characters Tailwind escapes in a class selector. */
const cssEscape = (name: string) => name.replace(/[^\w-]/g, (c) => `\\${c}`);

describe("style rules", () => {
  it("times all CSS motion on 111, 333, 666 or 1333 ms", () => {
    const wrong: string[] = [];
    for (const [file, text] of Object.entries({ ...css, ...vue })) {
      for (const time of timesIn(styleOf(file, text))) if (!STEPS.has(time)) wrong.push(`${file}: ${time}`);
    }
    expect(wrong).toEqual([]);
  });

  it("uses only duration-111, -333, -666 and -1333 in classes", () => {
    const wrong: string[] = [];
    for (const [file, text] of Object.entries({ ...vue, ...ts })) {
      for (const cls of classTimesIn(text)) {
        const value = cls.slice(cls.indexOf("-") + 1);
        if (!CLASS_STEPS.has(value)) wrong.push(`${file}: ${cls}`);
      }
    }
    expect(wrong).toEqual([]);
  });

  it("styles no class name that is also a Tailwind class", async () => {
    const sheet = css["./style.css"];
    const theme = sheet.match(/@theme[^{]*\{[\s\S]*?\n\}/)?.[0] ?? "";
    expect(theme).not.toBe("");
    const tailwind = await compile(`${theme}\n@tailwind utilities;`);

    const styled = new Map<string, string[]>();
    for (const [file, text] of Object.entries({ ...css, ...vue })) {
      for (const name of classSelectorsIn(styleOf(file, text))) styled.set(name, [...(styled.get(name) ?? []), file]);
    }
    const made = new Set([...tailwind.build([...styled.keys()]).matchAll(/\.((?:\\.|[\w-])+)/g)].map((m) => m[1]));
    const clashes = [...styled].filter(([name]) => made.has(cssEscape(name))).flatMap(([name, files]) => files.map((f) => `${f}: .${name}`));
    expect(clashes).toEqual([]);
  });

  it("writes sizes on the scale as token classes", () => {
    const tokens = rootTokens(css["./style.css"]);
    const pick = (pairs: [string, string][]) => new Map(pairs.flatMap(([token, name]) => (tokens.has(token) ? [[tokens.get(token)!, name]] : [])));
    const scale = {
      spacing: pick(["2", "3", "5", "8", "13", "21", "34", "55"].map((n) => [`s${n}`, n])),
      text: pick([["fs-xs", "10"], ["fs-sm", "12"], ["fs", "13"], ["fs-md", "16"], ["fs-lg", "21"], ["fs-xl", "26"], ["fs-2xl", "34"]]),
      radius: pick([["radius", "8"], ["radius-lg", "13"]]),
    };
    expect(scale.spacing.size).toBe(8);
    expect(scale.text.size).toBe(7);
    expect(scale.radius.size).toBe(2);

    const wrong: string[] = [];
    for (const [file, text] of Object.entries({ ...vue, ...ts })) {
      for (const [cls, use] of scaleHitsIn(text, scale)) wrong.push(`${file}: ${cls} (use ${use})`);
    }
    expect(wrong).toEqual([]);
    expect(scaleHitsIn('class="p-[0.1875rem] -mt-[0.5rem] text-[0.75rem] w-[16.25rem]"', scale)).toEqual([
      ["p-[0.1875rem]", "p-3"],
      ["-mt-[0.5rem]", "-mt-8"],
      ["text-[0.75rem]", "text-12"],
    ]);
  });

  it("finds the stylesheet and the components", () => {
    expect(Object.keys(css)).toContain("./style.css");
    expect(Object.keys(vue).length).toBeGreaterThan(100);
  });
});
