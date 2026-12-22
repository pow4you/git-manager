import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { formatDate, formatWhen, relativeTime, shortSha, weekdayName } from "./format";

const HOUR = 3600;
const DAY = 24 * HOUR;
/** Local time, so the days next to it do not depend on where the test runs. */
const NOW = new Date(2026, 11, 8, 14, 30).getTime() / 1000;

describe("times", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(NOW * 1000);
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("rounds down, before and after now", () => {
    expect(relativeTime(NOW - 20)).toBe("just now");
    expect(relativeTime(NOW - 100 * 60)).toBe("1 hour ago");
    expect(relativeTime(NOW - 2 * DAY)).toBe("2 days ago");
    expect(relativeTime(NOW + 20)).toBe("in less than a minute");
    expect(relativeTime(NOW + 100 * 60)).toBe("in 1 hour");
    expect(relativeTime(NOW + 3 * DAY)).toBe("in 3 days");
  });

  it("names the days next to now, and writes the others in full", () => {
    expect(formatWhen(NOW)).toMatch(/^Today .*30/);
    expect(formatWhen(NOW + DAY)).toMatch(/^Tomorrow .*30/);
    expect(formatWhen(NOW - DAY)).toMatch(/^Yesterday .*30/);
    expect(formatWhen(NOW + 2 * DAY)).toBe(formatDate(NOW + 2 * DAY));
    expect(formatDate(NOW)).toContain("2026");
    expect(formatDate(NOW + 7, true)).toMatch(/30.07/);
  });

  it("names a weekday as the dates do", () => {
    // 8 December 2026 is a Tuesday.
    expect(formatDate(NOW)).toContain(weekdayName(2).replace(/\.$/, ""));
    expect(new Set([0, 1, 2, 3, 4, 5, 6].map(weekdayName)).size).toBe(7);
  });
});

it("shortens a SHA to 7 characters", () => {
  expect(shortSha("444b330b6b741baf2cbf79099514c0feda4a7a77")).toBe("444b330");
});
