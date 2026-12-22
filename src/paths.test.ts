import { expect, it } from "vitest";
import { pathIn } from "./paths";

it("a file's full path uses its root's separators", () => {
  expect(pathIn("C:\\work\\card", "src/a.ts")).toBe("C:\\work\\card\\src\\a.ts");
  expect(pathIn("C:/work/card/", "src/a.ts")).toBe("C:/work/card/src/a.ts");
  expect(pathIn("/home/lea/card", "odd\\name.ts")).toBe("/home/lea/card/odd\\name.ts");
});
