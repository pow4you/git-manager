import { describe, expect, it } from "vitest";
import { ZOOM_STEPS, stepZoom, zoomLabel } from "./zoom";

describe("zoom", () => {
  it("steps up and down through the levels", () => {
    expect(stepZoom(1, 1)).toBe(1.1);
    expect(stepZoom(1, -1)).toBe(0.9);
    expect(stepZoom(1.25, -1)).toBe(1.1);
  });

  it("stops at either end", () => {
    expect(stepZoom(ZOOM_STEPS[0], -1)).toBe(ZOOM_STEPS[0]);
    expect(stepZoom(ZOOM_STEPS[ZOOM_STEPS.length - 1], 1)).toBe(ZOOM_STEPS[ZOOM_STEPS.length - 1]);
  });

  it("goes to the next step from a level between two", () => {
    expect(stepZoom(1.05, 1)).toBe(1.1);
    expect(stepZoom(1.05, -1)).toBe(1);
  });

  it("reads as a percentage", () => {
    expect(zoomLabel(0.67)).toBe("67 %");
    expect(zoomLabel(1.25)).toBe("125 %");
  });
});
