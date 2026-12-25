// @ts-expect-error type error without @types/node package
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { ROW_REM, textSizeFrom } from "./display";

/**
 * The colours of Settings › Accessibility, measured: every lane has a contrast of 3:1 with the
 * background, and lanes stay apart for the eyes their set is for (red, green and blue blindness after
 * Machado and others, 2009; no colours is lightness alone; distances in Oklab × 100). The usual metro
 * colours go down to 1.5.
 */
const css = readFileSync(new URL("./style.css", import.meta.url), "utf8") as string;
const palettes = readFileSync(new URL("./palettes.css", import.meta.url), "utf8") as string;

const SIGHT = {
  normal: [1, 0, 0, 0, 1, 0, 0, 0, 1],
  protan: [0.152286, 1.052583, -0.204868, 0.114503, 0.786281, 0.099216, -0.003882, -0.048116, 1.051998],
  deutan: [0.367322, 0.860646, -0.227968, 0.280085, 0.672501, 0.047413, -0.01182, 0.04294, 0.968881],
  tritan: [1.255528, -0.076749, -0.178779, -0.078411, 0.930809, 0.147602, 0.004733, 0.691367, 0.3039],
  mono: [0.2126, 0.7152, 0.0722, 0.2126, 0.7152, 0.0722, 0.2126, 0.7152, 0.0722],
};
type Sight = keyof typeof SIGHT;

const linear = (hex: string) =>
  [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
const luminance = (hex: string) => linear(hex).reduce((sum, c, i) => sum + c * [0.2126, 0.7152, 0.0722][i], 0);
function contrast(a: string, b: string) {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}
function seen(hex: string, m: number[]) {
  const c = linear(hex);
  const [r, g, b] = [0, 3, 6].map((i) => Math.min(1, Math.max(0, m[i] * c[0] + m[i + 1] * c[1] + m[i + 2] * c[2])));
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const n = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [
    0.2104542553 * l + 0.793617785 * n - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * n + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * n - 0.808675766 * s,
  ];
}
const apart = (a: string, b: string, eyes: readonly Sight[]) =>
  Math.min(...eyes.map((e) => 100 * Math.hypot(...seen(a, SIGHT[e]).map((x, i) => x - seen(b, SIGHT[e])[i]))));

/** The hex colours of tokens in the first block after `selector`. */
const colorsOf = (selector: string, token: string) => {
  expect(css).toContain(selector);
  const block = css.slice(css.indexOf(selector)).split("}")[0];
  return [...block.matchAll(new RegExp(`--${token}: (#[0-9a-f]{6})`, "g"))].map((m) => m[1]);
};
/** Every page background in light (bright) or dark mode, of all palettes. */
const backgrounds = [...(css + palettes).matchAll(/^ {2}--bg: (#[0-9a-f]{6});/gm)].map((m) => m[1]);
const PAGES = { light: backgrounds.filter((b) => luminance(b) > 0.5), dark: backgrounds.filter((b) => luminance(b) < 0.5) };

/** Whose eyes a set is for, and how far apart lanes next to each other and any two must be. */
const SETS: [string, Sight[], number, number][] = [
  ["universal", ["normal", "protan", "deutan", "tritan"], 17, 8],
  ["protan", ["normal", "protan"], 23, 14],
  ["deutan", ["normal", "deutan"], 23, 14],
  ["tritan", ["normal", "tritan"], 23, 14],
  ["mono", ["mono"], 18, 6],
];

describe.each(SETS)("lanes for %s", (vision, eyes, next, any) => {
  describe.each(["light", "dark"] as const)("%s", (theme) => {
    const lanes = colorsOf(theme === "light" ? `\n[data-vision="${vision}"] {` : `:root[data-theme="dark"][data-vision="${vision}"],`, "lane-\\d");

    it("stand out from every palette's background", () => {
      expect(lanes.length).toBe(9);
      expect(PAGES[theme].length).toBe(5);
      for (const lane of lanes) for (const page of PAGES[theme]) expect(contrast(lane, page), `${lane} on ${page}`).toBeGreaterThanOrEqual(3);
    });

    it("stay apart, most of all next to each other", () => {
      lanes.forEach((a, i) => {
        expect(apart(a, lanes[(i + 1) % lanes.length], eyes), `${a} and the next`).toBeGreaterThan(next);
        for (const b of lanes.slice(i + 1)) expect(apart(a, b, eyes), `${a} and ${b}`).toBeGreaterThan(any);
      });
    });

    if (vision === "tritan") return;
    it("tells good from bad, readable on every background", () => {
      const selector = `:root:root[data-vision="${vision}"][data-theme${theme === "dark" ? '="dark"' : ""}]`;
      const [good, bad] = ["ok", "danger"].map((token) => colorsOf(selector, token)[0]);
      expect(apart(good, bad, eyes)).toBeGreaterThan(18);
      for (const color of [good, bad]) for (const page of PAGES[theme]) expect(contrast(color, page), `${color} on ${page}`).toBeGreaterThanOrEqual(4.5);
    });
  });
});

it.each(["light", "dark"] as const)("high contrast reads at 7:1 on every background, %s", (theme) => {
  const selector = `:root:root[data-contrast="high"][data-theme${theme === "dark" ? '="dark"' : ""}]`;
  for (const token of ["text", "text-muted", "accent", "danger", "ok", "warn", "border"])
    for (const page of PAGES[theme]) expect(contrast(colorsOf(selector, token)[0], page), `${token} on ${page}`).toBeGreaterThanOrEqual(token === "border" ? 3 : 7);
});

it("has the same row heights as the stylesheet", () => {
  for (const [choice, rem] of Object.entries(ROW_REM)) {
    const at = choice === "normal" ? 0 : css.indexOf(`:root[data-density="${choice}"]`);
    expect(parseFloat(css.slice(at).match(/--row-base: ([\d.]+)/)?.[1] ?? "")).toBe(rem);
  }
});

it("makes a typed text size one that can be set", () => {
  expect(["130", "20", "900", "112.4", "", "big"].map(textSizeFrom)).toEqual([130, 80, 200, 112, null, null]);
});
