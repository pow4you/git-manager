import { describe, expect, it } from "vitest";
import { cn } from "./cn";

describe("cn", () => {
  it("lets the later class of a kind win", () => {
    expect(cn("text-fg", "text-muted")).toBe("text-muted");
    expect(cn("py-5 px-13", "p-0")).toBe("p-0");
    expect(cn("bg-btn hover:enabled:bg-btn-hover", "bg-transparent")).toBe("hover:enabled:bg-btn-hover bg-transparent");
    expect(cn("size-21", "size-pill")).toBe("size-pill");
    expect(cn("rounded-8", "rounded-13")).toBe("rounded-13");
  });

  it("tells sizes on our scale from colours", () => {
    expect(cn("text-13 text-fg", "text-muted")).toBe("text-13 text-muted");
    expect(cn("text-13 text-fg", "text-16")).toBe("text-fg text-16");
    expect(cn("shadow-btn", "shadow-primary")).toBe("shadow-primary");
  });

  it("keeps the inherited font family apart from the weight", () => {
    expect(cn("font-[family-name:inherit] font-medium", "font-normal")).toBe("font-[family-name:inherit] font-normal");
  });

  it("keeps a line height when a text size follows (our sizes set no line height)", () => {
    expect(cn("leading-[inherit] text-13", "text-12")).toBe("leading-[inherit] text-12");
  });

  it("joins Vue's class forms", () => {
    expect(cn("a", ["b", { c: true, d: false }], undefined)).toBe("a b c");
  });
});
