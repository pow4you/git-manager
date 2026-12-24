import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

// The keys depend on the system, which the module reads once: load it anew for each.
describe.each([
  { system: "Windows", platform: "Win32", mac: false, commit: "Ctrl+K", push: "Ctrl+Shift+K" },
  { system: "macOS", platform: "MacIntel", mac: true, commit: "⌘K", push: "⇧⌘K" },
])("shortcuts on $system", ({ platform, mac, commit, push }) => {
  let shortcuts: typeof import("./shortcuts");

  beforeEach(async () => {
    vi.stubGlobal("navigator", { platform });
    vi.resetModules();
    shortcuts = await import("./shortcuts");
  });
  afterEach(() => vi.unstubAllGlobals());

  /** Presses a key with Ctrl, or with Cmd on a Mac. */
  const press = (key: string, mods: { shift?: boolean; alt?: boolean; code?: string } = {}) =>
    shortcuts.shortcutFor({ key, code: mods.code, ctrlKey: !mac, metaKey: mac, altKey: !!mods.alt, shiftKey: !!mods.shift });

  it("tells K from Shift+K", () => {
    expect(press("k")).toBe("commit");
    expect(press("K", { shift: true })).toBe("push");
  });

  it("keeps the M20 keys", () => {
    expect(press("b")).toBe("branchPicker");
    expect(press("p")).toBe("search");
    expect(press("f")).toBe("graphSearch");
    expect(press("F", { shift: true })).toBe("sync");
  });

  it("selects HEAD with 0", () => {
    expect(press("0")).toBe("selectHead");
  });

  it("zooms with = or +, - and Shift+0", () => {
    expect(press("=")).toBe("zoomIn");
    expect(press("+", { shift: true })).toBe("zoomIn");
    expect(press("-")).toBe("zoomOut");
    expect(press(")", { code: "Digit0", shift: true })).toBe("zoomReset");
    expect(press("0", { code: "Digit0" })).toBe("selectHead");
  });

  it("ignores Alt, no modifier and the other system's", () => {
    expect(press("k", { alt: true })).toBeNull();
    const k = { key: "k", altKey: false, shiftKey: false };
    expect(shortcuts.shortcutFor({ ...k, ctrlKey: false, metaKey: false })).toBeNull();
    expect(shortcuts.shortcutFor({ ...k, ctrlKey: mac, metaKey: !mac })).toBeNull();
  });

  it("shows the system's keys", () => {
    expect(shortcuts.shortcutLabel("commit")).toBe(commit);
    expect(shortcuts.shortcutLabel("push")).toBe(push);
  });

  it("gives every key one action", () => {
    const labels = shortcuts.SHORTCUT_IDS.map(shortcuts.shortcutLabel);
    expect(new Set(labels).size).toBe(labels.length);
  });
});
