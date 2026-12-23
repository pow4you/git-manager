// Dev only: change IDs for the demo. The checked-out commit has three versions in a row, the last
// commit of "sliding-underline" four of which two went different ways, every other commit one.
import type { ChangeHistory, ChangeId, ChangeVersion, CommitDetail, ShownText } from "../api";
import fixture from "./fixture.json";

type Row = (typeof fixture.graph.rows)[number];
const rowOf = (hash: string) => fixture.graph.rows.find((r) => r.hash === hash);
const CHAINED = rowOf(fixture.branches.headHash as string)!;
const PARTED = fixture.graph.rows.find((r) => r.refs.some((l) => l.name === "sliding-underline"))!;

/** As the backend derives the ID of a commit that was never rewritten. */
const idOf = (hash: string) => [...hash.slice(0, 32)].map((c) => "zyxwvutsrqponmlk"[parseInt(c, 16)]).join("");
/** A made-up hash for an older version of a commit. */
const older = (row: Row, n: number) => [...row.hash].reverse().join("").slice(0, 39) + n;

function versionsOf(row: Row): ChangeVersion[] {
  const now = Math.floor(Date.now() / 1000);
  const v = (number: number, hash: string, from: string | null, how: string, hours: number, more: Partial<ChangeVersion> = {}): ChangeVersion => ({
    hash, number, from, how, at: now - hours * 3600, subject: row.subject,
    on: [], gone: false, patchChanged: !!from, messageChanged: false, diverged: false, ...more,
  });
  const [one, two, three] = [1, 2, 3].map((n) => older(row, n));
  if (row === CHAINED)
    return [
      v(3, row.hash, two, "Reshape main", 1, { on: ["refs/heads/main"] }),
      v(2, two, one, `Amend "${row.subject}"`, 5, { messageChanged: true }),
      v(1, one, null, "", 26, { subject: "Search", gone: true }),
    ];
  if (row === PARTED)
    return [
      v(4, row.hash, two, "Reshape sliding-underline", 2, { on: ["refs/heads/sliding-underline"], diverged: true }),
      v(3, three, two, "pull: forced-update", 3, { on: ["refs/remotes/origin/sliding-underline"], diverged: true, messageChanged: true, subject: "Finish sliding-underline, with a test" }),
      v(2, two, one, "rebase (pick)", 28, { patchChanged: false }),
      v(1, one, null, "", 50),
    ];
  return [v(1, row.hash, null, "", 0, { at: row.time, on: row.refs.map((r) => `refs/${r.kind === "remote" ? "remotes" : "heads"}/${r.name}`) })];
}
/** The commit in the demo's graph that `hash` is a version of. */
const nowOf = (hash: string) => [CHAINED, PARTED].find((r) => versionsOf(r).some((v) => v.hash === hash)) ?? rowOf(hash);

export function changeHistory(hash: string): ChangeHistory {
  const row = nowOf(hash);
  if (!row) throw `No commit ${hash}.`;
  const other = fixture.graph.rows.find((r) => r.refs.some((l) => l.name === "mixed"))!;
  const links = row === CHAINED ? [{ kind: "split" as const, cameFrom: true, id: idOf(other.hash), hash: other.hash, subject: other.subject }] : [];
  return { id: idOf(versionsOf(row).slice(-1)[0].hash), versions: versionsOf(row), links };
}

export function changeOf(hash: string): ChangeId {
  const { id, versions, links } = changeHistory(hash);
  return {
    id,
    number: versions.find((v) => v.hash === hash)?.number ?? 1,
    versions: versions.length,
    diverged: versions.some((v) => v.diverged),
    linked: links.length > 0,
  };
}

export const divergedChanges = () => [PARTED.hash];

const TEST = "src/search.test.ts";
/** The details of an older version: the commit's own, with a test file it had then. */
export function versionDetail(hash: string): CommitDetail | null {
  const row = nowOf(hash);
  if (!row || row.hash === hash) return null;
  const detail = (fixture.details as unknown as Record<string, CommitDetail>)[row.hash];
  const lines = { added: 8, deleted: 0, binary: false, capped: false };
  return { ...detail, hash, files: [...detail.files, { status: "A", path: TEST, oldPath: null, lines }] };
}

const TEST_PATCH = `diff --git a/${TEST} b/${TEST}\nnew file mode 100644\n--- /dev/null\n+++ b/${TEST}\n@@ -0,0 +1,3 @@\n+test("finds a word", () => {\n+  expect(search("one two")).toBe(2);\n+});\n`;
export function versionPatch(hash: string): ShownText {
  const row = nowOf(hash)!;
  const path = versionDetail(row.hash)?.files[0].path ?? (fixture.details as unknown as Record<string, CommitDetail>)[row.hash].files[0].path;
  const body = `diff --git a/${path} b/${path}\n--- a/${path}\n+++ b/${path}\n@@ -1,3 +1,3 @@\n export function start() {\n-  return null;\n+  return ${row.hash === hash ? "ready()" : "ready(true)"};\n }\n`;
  return { text: row.hash === hash ? body : body + TEST_PATCH, moreLines: row.hash === hash ? 0 : 120 };
}

export function versionDifference(old: string, now: string): ShownText {
  const at = (hash: string) => versionsOf(nowOf(hash)!).find((v) => v.hash === hash);
  if (at(now)?.from === old && !at(now)?.patchChanged) return { text: "", moreLines: 0 };
  return {
    text: `@@ src/search.ts: export function start()\n export function start() {\n--  return ready(true);\n++  return ready();\n }\n@@ ${TEST} (gone)\n-+test("finds a word", () => {\n-+  expect(search("one two")).toBe(2);\n-+});\n`,
    moreLines: 0,
  };
}
