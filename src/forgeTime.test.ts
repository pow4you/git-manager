import { describe, expect, it } from "vitest";
import { isoSecs, runDuration, shortDuration } from "./forgeTime";

describe("forge times", () => {
  it("formats durations shortly", () => {
    expect(shortDuration(42)).toBe("42s");
    expect(shortDuration(192)).toBe("3m 12s");
    expect(shortDuration(180)).toBe("3m");
    expect(shortDuration(3840)).toBe("1h 4m");
    expect(shortDuration(-5)).toBe("0s");
  });

  it("measures runs to their end, or to now while they run", () => {
    expect(runDuration("2026-12-01T10:00:00Z", "2026-12-01T10:03:12Z", false)).toBe(192);
    const start = isoSecs("2026-12-01T10:00:00Z")!;
    expect(runDuration("2026-12-01T10:00:00Z", "", true, start + 30)).toBe(30);
    expect(runDuration("", "", false)).toBeNull();
  });
});
