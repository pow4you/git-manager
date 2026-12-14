import { describe, expect, it } from "vitest";
import { cloneCommand, cloneFlags, everything, formatSize, isEverything, phaseOf, toOptions } from "./cloneOptions";

const today = new Date(2026, 11, 14);

describe("clone options", () => {
  it("start as everything", () => {
    const o = toOptions(everything(today));
    expect(isEverything(o)).toBe(true);
    expect(cloneCommand("https://x/y.git", "y", o)).toBe("git clone --progress https://x/y.git y");
    expect(everything(today).since).toBe("2025-12-14");
  });

  // The same cases as cloning.rs's tests, so the shown command is the one that runs.
  it("map to the backend's flags", () => {
    const o = toOptions({ ...everything(today), history: "depth", depth: 50, files: "needed", branches: "one", branch: "main", folders: "pick", submodules: true });
    expect(cloneFlags(o).join(" ")).toBe(
      "--depth=50 --filter=blob:none --single-branch --branch main --sparse --recurse-submodules --shallow-submodules --also-filter-submodules",
    );
    const since = toOptions({ ...everything(today), history: "since", since: "2025-12-14" });
    expect(cloneFlags(since).join(" ")).toBe("--shallow-since=2025-12-14 --no-single-branch");
  });

  it("ignore one branch until one is picked", () => {
    expect(toOptions({ ...everything(today), branches: "one" }).branch).toBeNull();
  });

  it("format sizes and phases", () => {
    expect(formatSize(840_000)).toBe("840 KB");
    expect(formatSize(1_234_000_000)).toBe("1.2 GB");
    expect(formatSize(12)).toBe("12 B");
    expect(phaseOf("Receiving objects")).toBe("receive");
    expect(phaseOf("Updating files")).toBe("checkout");
    expect(phaseOf("Counting objects")).toBe("connect");
  });
});
