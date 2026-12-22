import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it } from "vitest";
import { useDialogsStore } from "./dialogs";
import { useFileDropStore } from "./fileDrop";

describe("who gets files dropped on the window", () => {
  beforeEach(() => setActivePinia(createPinia()));

  it("is the repository list without a dialog, and nobody under one that takes none", () => {
    const [dialogs, drop] = [useDialogsStore(), useFileDropStore()];
    expect([drop.forRepositories, drop.taker]).toEqual([true, null]);
    const stash = dialogs.open("stash");
    expect([drop.forRepositories, drop.taker]).toEqual([false, null]);
    dialogs.close(stash);
    expect(drop.forRepositories).toBe(true);
  });

  it("is the dialog that takes files, while it is on top", () => {
    const [dialogs, drop] = [useDialogsStore(), useFileDropStore()];
    const got: string[] = [];
    const release = dialogs.open("release", { tag: null });
    const stop = drop.take(release.id, (paths) => got.push(...paths));
    drop.taker?.add(["C:/out/app.exe"]);
    expect(got).toEqual(["C:/out/app.exe"]);
    // The question whether to publish covers it.
    const question = dialogs.open("stash");
    expect(drop.taker).toBeNull();
    dialogs.close(question);
    expect(drop.taker?.dialog).toBe(release.id);
    stop();
    expect(drop.taker).toBeNull();
  });
});
