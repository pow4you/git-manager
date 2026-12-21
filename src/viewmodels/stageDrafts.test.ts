import { beforeEach, expect, it } from "vitest";
import type { Draft } from "./stageDrafts";
import { NO_DRAFT, hasDrafts, readDrafts, splitStage, stageDrafts, stageOf } from "./stageDrafts";

const text = (summary: string, description = ""): Draft => ({ summary, description, suggested: null });
const suggested = (summary: string): Draft => ({ summary, description: "", suggested: { summary, description: "" } });
const [player, cart, both] = [stageOf(["player.gd"]), stageOf(["cart.ts"]), stageOf(["player.gd", "cart.ts"])];

let drafts: ReturnType<typeof stageDrafts>;
beforeEach(() => {
  drafts = stageDrafts();
  drafts.open(readDrafts(undefined));
  drafts.move("", "c1");
});

it("brings a stage's message back when the same files are staged again", () => {
  drafts.move(player, "c1");
  drafts.write(text("Add heal", "Because."), "c1");
  expect(drafts.move(cart, "c1")).toEqual(NO_DRAFT);
  drafts.write(text("Total in euros"), "c1");
  expect(drafts.move("", "c1")).toEqual(NO_DRAFT);
  expect(drafts.move(player, "c1")).toEqual(text("Add heal", "Because."));
  expect(drafts.move(cart, "c1")).toEqual(text("Total in euros"));
});

it("keeps the message while files are added to the stage or taken out", () => {
  drafts.move(player, "c1");
  drafts.write(text("Add heal"), "c1");
  expect(drafts.move(both, "c1")).toEqual(text("Add heal"));
  drafts.write(text("Add heal and totals"), "c1");
  expect(drafts.move(player, "c1")).toEqual(text("Add heal and totals"));
});

it("gives what was typed before staging to the stage, and back when that was the wrong file", () => {
  drafts.write(text("Add heal"), "c1");
  expect(drafts.move(cart, "c1")).toEqual(text("Add heal"));
  expect(drafts.move("", "c1")).toEqual(text("Add heal"));
  expect(drafts.move(player, "c1")).toEqual(text("Add heal"));
  // Changed since: it belongs to this stage now.
  drafts.write(text("Add heal to the player"), "c1");
  expect(drafts.move("", "c1")).toEqual(NO_DRAFT);
  expect(drafts.move(cart, "c1")).toEqual(NO_DRAFT);
  expect(drafts.move(player, "c1")).toEqual(text("Add heal to the player"));
});

it("a stage's own message comes before what was typed without one, which is kept", () => {
  drafts.move(player, "c1");
  drafts.write(text("Add heal"), "c1");
  drafts.move("", "c1");
  drafts.write(text("Later"), "c1");
  expect(drafts.move(player, "c1")).toEqual(text("Add heal"));
  expect(drafts.move("", "c1")).toEqual(text("Later"));
});

it("a stage committed in a terminal takes its suggestion with it, not what was typed", () => {
  drafts.move(player, "c1");
  drafts.write(suggested("Add heal"), "c1");
  expect(drafts.move("", "c2", true)).toEqual(NO_DRAFT);
  expect(drafts.move(player, "c2")).toEqual(NO_DRAFT);
  drafts.write({ ...suggested("Add heal"), summary: "My words" }, "c2");
  expect(drafts.move("", "c3", true)).toEqual(text("My words"));
});

it("a commit that clears the fields forgets that stage only", () => {
  drafts.move(player, "c1");
  drafts.write(text("Add heal"), "c1");
  drafts.move(cart, "c1");
  drafts.write(text("Totals"), "c1");
  drafts.write(NO_DRAFT, "c1");
  expect(drafts.move("", "c2", true)).toEqual(NO_DRAFT);
  expect(drafts.move(cart, "c2")).toEqual(NO_DRAFT);
  expect(drafts.move(player, "c2")).toEqual(text("Add heal"));
});

it("forgets stages whose files were committed elsewhere, not ones that were stashed", () => {
  drafts.move(player, "c1");
  drafts.write(text("Add heal"), "c1");
  drafts.move("", "c1");
  drafts.prune(["cart.ts"], "c1");
  expect(hasDrafts(drafts.all())).toBe(true);
  drafts.prune(["player.gd"], "c2");
  expect(hasDrafts(drafts.all())).toBe(true);
  drafts.prune(["cart.ts"], "c2");
  expect(hasDrafts(drafts.all())).toBe(false);
});

it("has one message while a commit is split, whatever is staged", () => {
  const split = splitStage("c1");
  drafts.move(split, "c1");
  drafts.write(text("The original"), "c1");
  expect(drafts.move(split, "c1")).toEqual(text("The original"));
  expect(drafts.move("", "c2")).toEqual(NO_DRAFT);
  expect(hasDrafts(drafts.all())).toBe(false);
});

it("survives a restart, and reads the one draft of earlier versions", () => {
  drafts.move(player, "c1");
  drafts.write(text("Add heal"), "c1");
  const again = stageDrafts();
  again.open(readDrafts(JSON.parse(JSON.stringify(drafts.all()))));
  expect(again.move(player, "c1")).toEqual(text("Add heal"));
  again.open(readDrafts({ summary: "Old draft", description: "d", suggested: null }));
  expect(again.move(player, "c1")).toEqual(text("Old draft", "d"));
});

it("drops the stages not used longest", () => {
  for (let i = 0; i < 40; i++) {
    drafts.move(stageOf([`f${i}`]), "c1");
    drafts.write(text(`m${i}`), "c1");
  }
  expect(Object.keys(drafts.all().stages)).toHaveLength(30);
  expect(drafts.all().stages.f0).toBeUndefined();
});
