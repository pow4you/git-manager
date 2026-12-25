import { expect, it } from "vitest";
import { explain, isDirtyError } from "./problems";

const files = Array.from({ length: 20 }, (_, i) => `\tsrc/file${i}.ts`).join("\n");
const OVERWRITTEN = `error: Your local changes to the following files would be overwritten by merge:\n${files}\nPlease commit your changes or stash them before you merge.\nAborting`;

it("says a wall of files in one line, with the rest under Details", () => {
  const p = explain(OVERWRITTEN);
  expect(p.title).toBe("Your uncommitted changes are in the way");
  expect(p.todo).toBe("Commit or stash them, then try again.");
  expect(p.details).toContain("src/file19.ts");
  expect(p.way).toBe("changes");
});

it.each([
  ["fatal: unable to access 'https://x.org/a.git/': Could not resolve host: x.org", "The server cannot be reached"],
  ["remote: Invalid username or token.\nfatal: Authentication failed for 'https://github.com/a/b.git/'", "The server did not accept your sign-in"],
  ["To github.com:a/b.git\n ! [rejected] main -> main (fetch first)\nerror: failed to push some refs", "The remote has commits you do not have"],
  ["remote: error: GH006: Protected branch update failed\n ! [remote rejected] main -> main (protected branch hook declined)", "The server refused this push"],
  ["error: could not write: No space left on device", "The disk is full"],
])("knows %s", (error, title) => expect(explain(error).title).toBe(title));

it("leaves the app's own short sentences as they are", () => {
  const own = "main is checked out in the worktree /tmp/a; do it there.";
  expect(explain(own)).toEqual({ title: own, todo: null, details: null, way: null, putBack: false });
});

it("shows an unknown error's first line, never all of it", () => {
  const p = explain("hint: something\nfatal: bad object HEAD:\nmore\nlines");
  expect(p.title).toBe("bad object HEAD");
  expect(p.details).toContain("more");
  expect(explain("x ".repeat(400)).title.length).toBeLessThan(185);
});

it("says when everything was put back, without the marker", () => {
  const p = explain("lint failed\nput-back");
  expect(p.putBack).toBe(true);
  expect(p.title).toBe("lint failed");
  expect(p.details).toBeNull();
});

it("sends a missing sign-in to Accounts and hides its marker", () => {
  const p = explain("not-signed-in: Not signed in to github.com as lea.");
  expect(p.way).toBe("accounts");
  expect(p.title).toBe("Not signed in to github.com as lea.");
});

it("still offers a stash for the same errors", () => {
  expect(isDirtyError(OVERWRITTEN)).toBe(true);
  expect(isDirtyError("You have uncommitted changes. Commit or stash them first.")).toBe(true);
});
