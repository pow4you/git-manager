import { describe, expect, it } from "vitest";
import { compareVersions, nextVersion } from "./tagVersions";

describe("tag versions", () => {
  it("sorts newest first, numbers by value", () => {
    expect(["v1.9.0", "v1.10.0", "v1.2.0", "nightly"].sort(compareVersions)).toEqual(["v1.10.0", "v1.9.0", "v1.2.0", "nightly"]);
  });

  it("suggests the next patch version", () => {
    expect(nextVersion(["v1.9.0", "v1.10.0"])).toBe("v1.10.1");
    expect(nextVersion(["2.3", "release"])).toBe("2.4");
    expect(nextVersion(["release"])).toBe("");
  });
});
