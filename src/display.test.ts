import { expect, it, vi } from "vitest";
import type { Settings, SystemDisplay } from "@/gateway/app";

vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {}, removeItem: () => {} });
});
const { followsSystem, shownDisplay } = await import("./display");

const saved = (more: Partial<Settings> = {}) =>
  ({ colorVision: "usual", laneShapes: false, highContrast: false, textScale: 100, density: "normal", ownDisplay: [], ...more }) as unknown as Settings;
const system: SystemDisplay = { colorVision: "deutan", laneShapes: true, highContrast: null, textScale: 123 };

it("shows what the system says until something is picked here", () => {
  expect(shownDisplay(saved(), system)).toMatchObject({ colorVision: "deutan", laneShapes: true, highContrast: false, textScale: 123 });
  const own = saved({ laneShapes: false, textScale: 90, ownDisplay: ["laneShapes", "textScale"] });
  expect(shownDisplay(own, system)).toMatchObject({ colorVision: "deutan", laneShapes: false, textScale: 90 });
});

it("falls back to the usual look when the system says nothing", () => {
  expect(shownDisplay(saved(), null)).toMatchObject({ colorVision: "usual", laneShapes: false, highContrast: false, textScale: 100 });
});

it("says which of them are the system's", () => {
  expect(followsSystem("textScale", [], system)).toBe(true);
  expect(followsSystem("textScale", ["textScale"], system)).toBe(false);
  expect(followsSystem("highContrast", [], system)).toBe(false);
});
