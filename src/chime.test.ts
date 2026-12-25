import { beforeEach, expect, test, vi } from "vitest";

/** Enough of an AudioContext to count the tones that are started. */
let started = 0;
let state: "suspended" | "running" = "running";
let changed: (() => void) | null = null;
class FakeAudio {
  currentTime = 0;
  destination = {};
  get state() {
    return state;
  }
  resume = () => Promise.resolve();
  addEventListener = (_: string, run: () => void) => (changed = run);
  removeEventListener = () => (changed = null);
  private node() {
    const param = { value: 0, setValueAtTime() {}, linearRampToValueAtTime() {}, exponentialRampToValueAtTime() {} };
    const node = { frequency: param, gain: param, delayTime: param, connect: (to: unknown) => to, start: () => started++, stop() {} };
    return node;
  }
  createOscillator = () => this.node();
  createGain = () => this.node();
  createDelay = () => this.node();
  createBiquadFilter = () => this.node();
}

beforeEach(() => {
  started = 0;
  state = "running";
  changed = null;
  vi.resetModules();
  vi.stubGlobal("AudioContext", FakeAudio);
});

test("the sound is warmed up once at the start", async () => {
  const { warmUp } = await import("./chime");
  warmUp();
  expect(started).toBe(2);
  warmUp();
  expect(started).toBe(2);
});

test("where sound waits for a click, the warm-up does too", async () => {
  state = "suspended";
  const { warmUp } = await import("./chime");
  warmUp();
  expect(started).toBe(0);
  state = "running";
  changed?.();
  expect(started).toBe(2);
});

test("with sounds off, nothing is warmed up", async () => {
  const { setSounds, warmUp } = await import("./chime");
  setSounds(false);
  warmUp();
  expect(started).toBe(0);
});
