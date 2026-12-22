import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useDialogsStore } from "@/stores/dialogs";
import { askingToDownload, missingContents } from "./downloads";

// The history view-model needs a window; only its constant is wanted here.
vi.mock("./history", () => ({ NOT_DOWNLOADED: "not-downloaded" }));

/** Answers the question that opens next, and gives what it said. */
function answer(yes: boolean): Promise<string> {
  return vi.waitFor(() => {
    const [request] = useDialogsStore().stack;
    if (request?.kind !== "confirm") throw new Error("nothing asked yet");
    request.resolve(yes);
    return request.message;
  });
}

describe("asking before a batch download", () => {
  beforeEach(() => setActivePinia(createPinia()));

  it("reads the count from the error", () => {
    expect(missingContents("not-downloaded: 37")).toBe(37);
    expect(missingContents("not-downloaded: fatal: lazy fetching disabled")).toBe(0);
    expect(missingContents("fatal: bad object 37")).toBeNull();
  });

  it("asks nothing when everything is here", async () => {
    const read = vi.fn(async () => "plan");
    expect(await askingToDownload(read)).toBe("plan");
    expect(read.mock.calls).toEqual([[false]]);
  });

  it("says how many are missing, then reads again with the download", async () => {
    const read = vi.fn(async (download: boolean) => {
      if (!download) throw "not-downloaded: 37";
      return "plan";
    });
    const result = askingToDownload(read);
    expect(await answer(true)).toContain("37");
    expect(await result).toBe("plan");
    expect(read.mock.calls).toEqual([[false], [true]]);
  });

  it("downloads nothing after a no", async () => {
    const read = vi.fn(async () => Promise.reject("not-downloaded: 2"));
    const result = askingToDownload(read);
    await answer(false);
    expect(await result).toBeNull();
    expect(read).toHaveBeenCalledTimes(1);
  });

  it("passes other errors on", async () => {
    await expect(askingToDownload(() => Promise.reject("fatal: no"))).rejects.toBe("fatal: no");
  });
});
