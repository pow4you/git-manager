import { describe, expect, it } from "vitest";
import { SHORTCUT_IDS, shortcutFor, shortcutLabel } from "./shortcuts";

const press = (key: string, mods: { shift?: boolean; alt?: boolean; meta?: boolean } = {}) =>
  shortcutFor({ key, ctrlKey: true, metaKey: !!mods.meta, altKey: !!mods.alt, shiftKey: !!mods.shift });

describe("shortcuts", () => {
  it("tells Ctrl+K from Ctrl+Shift+K", () => {
    expect(press("k")).toBe("commit");
    expect(press("K", { shift: true })).toBe("push");
  });

  it("keeps the M20 keys", () => {
    expect(press("b")).toBe("branchPicker");
    expect(press("p")).toBe("search");
    expect(press("f")).toBe("graphSearch");
    expect(press("F", { shift: true })).toBe("sync");
  });

  it("selects HEAD with Ctrl+0", () => {
    expect(press("0")).toBe("selectHead");
  });

  it("zooms with Ctrl+= or Ctrl++, Ctrl+- and Ctrl+Shift+0", () => {
    expect(press("=")).toBe("zoomIn");
    expect(press("+", { shift: true })).toBe("zoomIn");
    expect(press("-")).toBe("zoomOut");
    expect(shortcutFor({ key: ")", code: "Digit0", ctrlKey: true, metaKey: false, altKey: false, shiftKey: true })).toBe("zoomReset");
    expect(shortcutFor({ key: "0", code: "Digit0", ctrlKey: true, metaKey: false, altKey: false, shiftKey: false })).toBe("selectHead");
  });

  it("ignores Alt and keys without Ctrl", () => {
    expect(press("k", { alt: true })).toBeNull();
    expect(shortcutFor({ key: "k", ctrlKey: false, metaKey: false, altKey: false, shiftKey: false })).toBeNull();
  });

  it("gives every key one action", () => {
    const labels = SHORTCUT_IDS.map(shortcutLabel);
    expect(new Set(labels).size).toBe(labels.length);
  });
});
