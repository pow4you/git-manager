import { describe, expect, it } from "vitest";

/**
 * Rules for the app's own words, checked over every locale file (M40):
 * - No string ends in an ellipsis. A button that opens a dialog says what it does ("Clone"), and a
 *   state that is under way says what is happening ("Loading"); the dots added nothing.
 */

const locales = import.meta.glob<Record<string, unknown>>("./locales/**/*.json", { import: "default", eager: true });

/** Every string in a locale file, as `file: key.path`. */
function strings(): [string, string][] {
  const out: [string, string][] = [];
  const walk = (where: string, value: unknown) => {
    if (typeof value === "string") out.push([where, value]);
    else if (value && typeof value === "object") for (const [k, v] of Object.entries(value)) walk(`${where}.${k}`, v);
  };
  for (const [file, data] of Object.entries(locales)) walk(`${file}:`, data);
  return out;
}

describe("text rules", () => {
  it("finds the locale strings", () => {
    expect(strings().length).toBeGreaterThan(500);
  });

  it("ends no string in an ellipsis", () => {
    const dotted = strings()
      .filter(([, s]) => s.split("|").some((part) => /(\.\.\.|…)\s*$/.test(part)))
      .map(([where, s]) => `${where} ${s}`);
    expect(dotted).toEqual([]);
  });
});
