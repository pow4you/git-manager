// @ts-expect-error type error without @types/node package
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { ROW_REM, TEXT_SCALE } from "./display";

/**
 * The colour-blind-safe lanes, measured: every colour has a contrast of 3:1 with the background, and
 * lanes stay apart with normal sight and with red, green and blue blindness (Machado and others, 2009;
 * distances in Oklab × 100). The metro colours go down to 1.5.
 */
const css = readFileSync(new URL("./style.css", import.meta.url), "utf8") as string;
const palettes = readFileSync(new URL("./palettes.css", import.meta.url), "utf8") as string;

const SIGHT = {
  normal: [1, 0, 0, 0, 1, 0, 0, 0, 1],
  protan: [0.152286, 1.052583, -0.204868, 0.114503, 0.786281, 0.099216, -0.003882, -0.048116, 1.051998],
  deutan: [0.367322, 0.860646, -0.227968, 0.280085, 0.672501, 0.047413, -0.01182, 0.04294, 0.968881],
  tritan: [1.255528, -0.076749, -0.178779, -0.078411, 0.930809, 0.147602, 0.004733, 0.691367, 0.3039],
};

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
const apart = (a: string, b: string) =>
  Math.min(...Object.values(SIGHT).map((m) => 100 * Math.hypot(...seen(a, m).map((x, i) => x - seen(b, m)[i]))));

const lanesOf = (selector: string) => {
  const block = css.slice(css.indexOf(`${selector} {`)).split("}")[0];
  return [...block.matchAll(/--lane-\d: (#[0-9a-f]{6})/g)].map((m) => m[1]);
};
/** Every page background in light (bright) or dark mode, of all palettes. */
const backgrounds = [...(css + palettes).matchAll(/^ {2}--bg: (#[0-9a-f]{6});/gm)].map((m) => m[1]);

describe.each([
  ["light", ':root[data-lanes="safe"]', backgrounds.filter((b) => luminance(b) > 0.5)],
  ["dark", ':root[data-lanes="safe"][data-theme="dark"]', backgrounds.filter((b) => luminance(b) < 0.5)],
])("colour-blind-safe lanes, %s", (_, selector, pages) => {
  const lanes = lanesOf(selector);

  it("stand out from every palette's background", () => {
    expect(lanes.length).toBe(9);
    expect(pages.length).toBe(5);
    for (const lane of lanes) for (const page of pages) expect(contrast(lane, page), `${lane} on ${page}`).toBeGreaterThanOrEqual(3);
  });

  it("stay apart, most of all next to each other", () => {
    lanes.forEach((a, i) => {
      expect(apart(a, lanes[(i + 1) % lanes.length]), `${a} and the next`).toBeGreaterThan(17);
      for (const b of lanes.slice(i + 1)) expect(apart(a, b), `${a} and ${b}`).toBeGreaterThan(8);
    });
  });
});

it("has the same text scales and row heights as the stylesheet", () => {
  const value = (attribute: string, choice: string, token: string) => {
    const at = choice === "normal" ? css.indexOf(":root") : css.indexOf(`:root[data-${attribute}="${choice}"]`);
    return parseFloat(css.slice(at).match(new RegExp(`--${token}: ([\\d.]+)`))?.[1] ?? "");
  };
  for (const [choice, scale] of Object.entries(TEXT_SCALE)) expect(value("text", choice, "text-scale")).toBe(scale);
  for (const [choice, rem] of Object.entries(ROW_REM)) expect(value("density", choice, "row-base")).toBe(rem);
});
