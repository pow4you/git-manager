import { describe, expect, it } from "vitest";
import type { Segment } from "./gateway/history";
import { laneStep } from "./laneSteps";

const row = (col: number, top: Segment[], bottom: Segment[]) => ({ col, top, bottom });
// 0  M      merge on lane 0, its second parent on lane 1
// 1  | o    lane 1
// 2  o |    lane 0
// 3  | o    lane 1, last commit of that branch
// 4  o/     both lines end here
// 5  o      no other lane passes; far from the branch
const rows = [
  row(0, [], [[0, 0], [0, 1]]),
  row(1, [[0, 0], [1, 1]], [[0, 0], [1, 1]]),
  row(0, [[0, 0], [1, 1]], [[0, 0], [1, 1]]),
  row(1, [[0, 0], [1, 1]], [[0, 0], [1, 1]]),
  row(0, [[0, 0], [1, 0]], [[0, 0]]),
  row(0, [[0, 0]], []),
];

describe("laneStep", () => {
  it("goes to the nearest commit on the lane next to it, down first", () => {
    expect(laneStep(rows, 0, 1)).toBe(1);
    expect(laneStep(rows, 2, 1)).toBe(3);
    expect(laneStep(rows, 1, -1)).toBe(2);
    expect(laneStep(rows, 4, 1)).toBe(3);
  });

  it("goes to the nearest branch when no lane passes, and stays without one", () => {
    expect(laneStep(rows, 5, 1)).toBe(3);
    expect(laneStep(rows, 2, -1)).toBe(2);
    expect(laneStep([rows[5]], 0, 1)).toBe(0);
    expect(laneStep([], -1, 1)).toBe(-1);
  });

  it("walks 24 lanes one at a time, and back", () => {
    const N = 24;
    const all = Array.from({ length: N }, (_, i): Segment => [i, i]);
    const wide = Array.from({ length: N }, (_, i) => row(i, all, all));
    let at = 0;
    for (let lane = 1; lane < N; lane++) {
      at = laneStep(wide, at, 1);
      expect(wide[at].col).toBe(lane);
    }
    for (let lane = N - 2; lane >= 0; lane--) {
      at = laneStep(wide, at, -1);
      expect(wide[at].col).toBe(lane);
    }
  });
});
