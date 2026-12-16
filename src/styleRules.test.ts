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

  it("finds the stylesheet and the components", () => {
    expect(Object.keys(css)).toContain("./style.css");
    expect(Object.keys(vue).length).toBeGreaterThan(100);
  });
});
