import { describe, expect, it } from "vitest";
import { newest } from "./newest";

describe("newest", () => {
  it("keeps only the latest request current", () => {
    const requests = newest();
    const first = requests.begin();
    expect(first()).toBe(true);
    const second = requests.begin();
    expect(first()).toBe(false);
    expect(second()).toBe(true);
  });

  it("drops every request on its way", () => {
    const requests = newest();
    const one = requests.begin();
    requests.drop();
    expect(one()).toBe(false);
    expect(requests.begin()()).toBe(true);
  });

  it("checks what is current without starting a request", () => {
    const requests = newest();
    const unchanged = requests.still();
    expect(unchanged()).toBe(true);
    requests.begin();
    expect(unchanged()).toBe(false);
  });

  it("keeps separate counters apart", () => {
    const a = newest();
    const b = newest();
    const fromA = a.begin();
    b.begin();
    expect(fromA()).toBe(true);
  });
});
