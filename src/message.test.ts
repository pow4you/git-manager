import { describe, expect, it } from "vitest";
import { messageText } from "./message";

describe("messageText", () => {
  it("puts a blank line between summary and description", () => {
    expect(messageText({ summary: " Add x ", description: "Why\n" })).toBe("Add x\n\nWhy");
    expect(messageText({ summary: "Add x", description: "  " })).toBe("Add x");
  });

  it("keeps the first line empty without a summary, so the description is not taken for one", () => {
    expect(messageText({ summary: "", description: "Why" }).split("\n")[0]).toBe("");
    expect(messageText({ summary: " ", description: "" })).toBe("");
  });
});
