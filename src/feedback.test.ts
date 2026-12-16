import { describe, expect, it } from "vitest";
import { issueUrl, reportBody, reportTitle, URL_MAX } from "./feedback";

describe("reportBody", () => {
  it("puts the description first and only what was ticked after it", () => {
    const body = reportBody({ kind: "idea", description: "  Dark graph lines  " });
    expect(body.startsWith("Dark graph lines\n")).toBe(true);
    expect(body).toContain("**Kind:** Idea");
    expect(body).not.toContain("### System");
    expect(body).not.toContain("Log (");
  });

  it("lists versions, crashes, errors and the log", () => {
    const body = reportBody({
      kind: "crash",
      description: "",
      context: { version: "0.1.0", os: "windows x86_64", gitVersion: "2.47.0" },
      crashes: [{ at: "2026-12-17T10:00:00.000Z", version: "0.1.0", os: "windows x86_64", thread: "main", location: "src/x.rs:3", message: "boom", backtrace: "frame" }],
      errors: [{ at: 0, message: "TypeError: x", source: "uncaught" }],
      log: "a\nb\n",
    });
    expect(body).toContain("_No description._");
    expect(body).toContain("- git 2.47.0");
    expect(body).toContain("### Crash at 2026-12-17T10:00:00.000Z");
    expect(body).toContain("1970-01-01T00:00:00.000Z uncaught: TypeError: x");
    expect(body).toContain("Log (last 2 lines)");
  });

  it("fences text that has backticks of its own", () => {
    const body = reportBody({ kind: "bug", description: "x", log: "```\nnot the end" });
    expect(body).toContain("````\n```\nnot the end\n````");
  });
});

describe("reportTitle", () => {
  it("names the kind", () => expect(reportTitle("bug", " Graph flickers ")).toBe("Bug: Graph flickers"));
});

describe("issueUrl", () => {
  it("fills title and body", () => {
    const { url, fits } = issueUrl("Bug: x", "a b", "paste");
    expect(fits).toBe(true);
    const params = new URL(url).searchParams;
    expect(params.get("title")).toBe("Bug: x");
    expect(params.get("body")).toBe("a b");
  });

  it("leaves a long body out", () => {
    const { url, fits } = issueUrl("t", "x".repeat(URL_MAX), "paste");
    expect(fits).toBe(false);
    expect(new URL(url).searchParams.get("body")).toBe("paste");
  });
});
