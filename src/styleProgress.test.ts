// @ts-expect-error type error without @types/node package
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

/**
 * The move to classes (M36), counted. A style that lives away from its element is what made the UI
 * hard to edit: a global rule, a parent reaching into a child (:deep, :slotted), a <style> block
 * apart from the markup, a native <button> styled by the global button rules. Each count may only
 * go down. When you lower one, lower its number here too, so it cannot creep back up; the test
 * says which.
 */
const LEFT = {
  /** Components with a <style> block of their own. */
  styleBlocks: 0,
  /** A parent styling inside a child component. */
  deep: 0,
  /** A component styling what it is given in its slot. */
  slotted: 0,
  /** Native <button>s, styled by the global button rules; ui/Button is the one button (the 2 left are in it). */
  nativeButtons: 2,
  /** Rules in style.css below "Global rules (legacy)"; the base above it is the page, surfaces and animations. */
  globalRules: 0,
};

const vue = import.meta.glob<string>(["./**/*.vue"], { query: "?raw", import: "default", eager: true });
const sheet = readFileSync(new URL("./style.css", import.meta.url), "utf8") as string;

const sum = (f: (text: string) => number) => Object.values(vue).reduce((n, text) => n + f(text), 0);
const count = (re: RegExp) => (text: string) => text.match(re)?.length ?? 0;

/** Selectors with a block, below the legacy marker (comments and keyframe steps left out). */
function legacyRules(): number {
  const legacy = sheet.slice(sheet.indexOf("Global rules (legacy)")).replace(/\/\*[\s\S]*?\*\//g, "");
  const plain = legacy.replace(/@keyframes[^{]*\{(?:[^{}]*\{[^{}]*\})*[^{}]*\}/g, "").replace(/@tailwind[^;]*;/g, "");
  return [...plain.matchAll(/([^{};]+)\{/g)].filter((m) => !m[1].trim().startsWith("@")).length;
}

const now = {
  styleBlocks: sum((text) => (/<style\b/.test(text) ? 1 : 0)),
  deep: sum(count(/:deep\(/g)),
  slotted: sum(count(/:slotted\(/g)),
  nativeButtons: sum(count(/<button\b/g)),
  globalRules: legacyRules(),
};

describe("styles live on their elements", () => {
  for (const key of Object.keys(LEFT) as (keyof typeof LEFT)[]) {
    it(`${key}: ${LEFT[key]} left`, () => {
      if (LEFT[key] > 0 || now[key] > 0) {
        expect(now[key], `${key} went up to ${now[key]}: put the style on the element instead (docs/styling.md)`).toBeLessThanOrEqual(LEFT[key]);
        expect(now[key], `${key} went down to ${now[key]}: set LEFT.${key} in src/styleProgress.test.ts to ${now[key]}`).toBe(LEFT[key]);
      }
    });
  }
});
