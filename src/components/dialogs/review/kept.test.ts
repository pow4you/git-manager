import { describe, expect, it } from "vitest";
import type { Block, CommitPlan } from "@/api";
import { carryOver, keepBoard, sameBoard } from "./kept";
import type { Card, Group, LaneState } from "./review";

const block = (id: string, path: string, symbol: string) =>
  ({ id, path, symbol, whole: false, lines: [{ id: `${id}-1` }, { id: `${id}-2` }] }) as Block;

/** One commit for each list of blocks, the second one on a new branch. */
function board(...commits: Block[][]) {
  const lanes: LaneState[] = [
    { id: 0, branch: "main", kind: "current", start: null, parent: null, reason: "" },
    { id: 1, branch: "feat/two", kind: "new", start: "main", parent: null, reason: "" },
  ];
  const plan = { units: commits.flat(), lanes, commits: commits.map((c) => ({ units: c.map((u) => u.id) })) } as unknown as CommitPlan;
  let key = 1;
  const card = (u: Block): Card => ({ key: key++, unit: u.id, lines: u.lines.map((l) => l.id) });
  const groups = commits.map(
    (c, i): Group => ({ id: i + 1, summary: `Suggested ${i + 1}`, description: "", cards: c.map(card), auto: true, lane: i ? 1 : 0 }),
  );
  return { plan, lanes, groups };
}
/** Through the storage and back. */
const stored = <T>(value: T): T => JSON.parse(JSON.stringify(value));

const box = block("a", "src/search.ts", "box");
const readme = block("b", "readme.md", "top level");

describe("the kept board of the split sheet", () => {
  it("comes back whole for the same changes, with split blocks", () => {
    const { plan, lanes, groups } = board([box], [readme]);
    const out = [{ key: 9, unit: "a", lines: ["a-2"] }];
    groups[0].cards[0].lines = ["a-1"];
    Object.assign(groups[0], { summary: "Mine", auto: false });
    expect(sameBoard(stored(keepBoard(plan, lanes, groups, out)), plan)).toEqual({ lanes, groups, out });
  });

  it("gives typed texts to the commits they fit after new edits", () => {
    const old = board([box], [readme]);
    Object.assign(old.groups[0], { summary: "Mine", auto: false });
    Object.assign(old.lanes[1], { branch: "docs/mine", typed: true });
    const kept = stored(keepBoard(old.plan, old.lanes, old.groups, []));

    // The function was edited again, so its block has another id.
    const now = board([block("c", "src/other.ts", "f")], [block("a2", "src/search.ts", "box")], [readme]);
    now.groups[2].lane = 1;
    expect(sameBoard(kept, now.plan)).toBeNull();
    expect(carryOver(kept, now.plan, now.lanes, now.groups)).toBe(true);
    expect(now.groups.map((g) => [g.summary, g.auto])).toEqual([
      ["Suggested 1", true],
      ["Mine", false],
      ["Suggested 3", true],
    ]);
    expect(now.lanes[1].branch).toBe("docs/mine");
  });

  it("changes nothing when no commit fits", () => {
    const old = board([box]);
    Object.assign(old.groups[0], { summary: "Mine", auto: false });
    const now = board([readme]);
    expect(carryOver(stored(keepBoard(old.plan, old.lanes, old.groups, [])), now.plan, now.lanes, now.groups)).toBe(false);
    expect(now.groups[0].summary).toBe("Suggested 1");
  });
});
