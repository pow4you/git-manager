import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { keyOf } from "./chime";
import { NOTICED, startProgress, widths } from "./progress";
import { streakHit } from "./supersaw";

beforeEach(() => {
  vi.useFakeTimers();
  const kept = new Map<string, string>();
  vi.stubGlobal("localStorage", { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => kept.set(k, v) });
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

const states = (p: ReturnType<typeof startProgress>) => p.sections.map((s) => s.state).join(" ");

describe("section widths", () => {
  it("lie between how long a section takes and all the same", () => {
    const [short, long] = widths([1000, 30_000]);
    expect(long / short).toBeGreaterThan(3);
    expect(long / short).toBeLessThan(5);
    expect(short + long).toBeCloseTo(1);
  });
  it("never lose a short one", () => {
    for (const w of widths([1, 60_000, 60_000, 60_000])) expect(w).toBeGreaterThan(0.08);
  });
});

describe("progress", () => {
  it("shows once it takes a moment", () => {
    const p = startProgress("push");
    vi.advanceTimersByTime(NOTICED - 1);
    expect(p.shown).toBe(false);
    vi.advanceTimersByTime(1);
    expect(p.shown).toBe(true);
    const quick = startProgress("push");
    quick.finish();
    vi.advanceTimersByTime(NOTICED);
    expect(quick.shown).toBe(false);
  });

  it("goes from part to part and never back", () => {
    const p = startProgress("sync");
    p.part("receive", 60);
    p.part("connect", 10);
    p.part("receive", 20);
    expect(states(p)).toBe("done now waiting waiting");
    expect(p.sections[1].percent).toBe(60);
    p.part("look");
    expect(states(p)).toBe("done done skipped now");
    p.finish();
    expect(states(p)).toBe("done done skipped done");
  });

  it("learns how long parts take", () => {
    const wide = () => startProgress("push").sections[0].width;
    const before = wide();
    const p = startProgress("push");
    vi.advanceTimersByTime(20_000);
    p.part("send", 0);
    expect(wide()).toBeGreaterThan(before);
  });

  it("has a section for each step, and puts many together", () => {
    const p = startProgress("commit");
    p.steps([{ name: "One", size: 1 }, { name: "Two", size: 9 }]);
    p.step(1, 2);
    expect(states(p)).toBe("done now");
    expect(p.sections[1].width).toBeGreaterThan(p.sections[0].width);

    const many = startProgress("reshape");
    many.step(0, 100);
    expect(many.sections.length).toBeLessThanOrEqual(8);
    many.step(6, 100);
    expect(many.sections[0]).toMatchObject({ from: 1, to: 13, state: "now", percent: 46 });
  });

  it("counts a rebase's commits inside the part it belongs to", () => {
    const p = startProgress("pull");
    p.part("files");
    p.step(1, 4);
    expect(p.sections[3]).toMatchObject({ part: "files", percent: 25 });
  });

  it("marks the part that failed", () => {
    const p = startProgress("push");
    p.part("send", 30);
    p.fail();
    p.finish();
    expect(states(p)).toBe("done failed waiting");
    expect(p.over).toBe("failed");
  });
});

it("is not marked as failed when the user stopped it", () => {
  const p = startProgress("push");
  p.part("send", 30);
  p.stop();
  p.fail();
  expect(states(p)).toBe("done now waiting");
  expect(p.over).toBe("stopped");
});

it.each([2, 3, 4, 5, 8, 12])("plays up one chord over %i sections, never down, and the last rings longest", (count) => {
  const keys = Array.from({ length: count }, (_, i) => keyOf(i, count));
  expect(keys[0].pitch).toBe(220);
  keys.slice(1).forEach((k, i) => expect(k.pitch).toBeGreaterThanOrEqual(keys[i].pitch));
  expect(keys[count - 1].rings).toBeGreaterThan(keys[0].rings);
});

it("is tuned so that overtones meet exactly and nothing beats", () => {
  const pitches = [5, 12].flatMap((count) => Array.from({ length: count }, (_, i) => keyOf(i, count).pitch));
  const overtones = pitches.flatMap((p) => [1, 2, 3, 4, 5, 6].map((n) => p * n));
  for (const a of overtones) for (const b of overtones) if (a !== b) expect(Math.abs(a - b)).toBeGreaterThan(20);
});

// Not used now, but kept in working order.
it.each([2, 5, 8])("supersaw: counts up over %i sections: every hit higher, the last with every layer", (count) => {
  const hits = Array.from({ length: count }, (_, i) => streakHit(i, count));
  hits.slice(1).forEach((hit, i) => {
    expect(hit.layers[0].pitch).toBeGreaterThan(hits[i].layers[0].pitch);
    expect(hit.layers.length).toBeGreaterThanOrEqual(hits[i].layers.length);
    expect(hit.power).toBeGreaterThan(hits[i].power);
  });
  expect(hits.map((h) => h.last).indexOf(true)).toBe(count - 1);
  expect(hits[count - 1].layers.length).toBe(4);
});

it("supersaw: one full hit for work in a single section", () => {
  expect(streakHit(0, 1)).toMatchObject({ last: true, power: 4 });
});
