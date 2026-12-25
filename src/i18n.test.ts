import { describe, expect, it } from "vitest";
import { t } from "@/i18n";

describe("names in sentences", () => {
  it("are put in as they are", () => {
    const branch = "{sha} @:app.title | <b>x</b> $1";
    expect(t("dialogs.reshape.title", { branch })).toBe(`Reshape branch ${branch}`);
  });

  it("cannot turn the direction of the rest", () => {
    const shown = t("dialogs.reshape.titleFrom", { branch: "a\u202egpj", sha: "1234567" });
    expect(shown).toBe("Reshape \u2068a\u202egpj\u2069 from commit 1234567");
  });
});
