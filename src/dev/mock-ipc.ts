// Dev only: lets the UI run in a plain browser (`pnpm dev`, no Tauri) using backend output
// recorded from a real repository. Regenerate fixture.json with the `dump_ui_fixture` test in
// src-tauri/src/checks/fixture_tests.rs. Writes only pretend to succeed; reshape keeps a little state
// so the operation bar and undo button can be seen.
import { lacedAnswer, plainArgs, strangeError } from "./strange";
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import fixture from "./fixture.json";
import type { RefLabel, Settings, WorktreeRow } from "../api";
import type { MockCommit } from "./mockLayout";
import { fold, layout } from "./mockLayout";
import * as changes from "./mockChanges";
import { branchingFor, periodName } from "../layout";

type Args = Record<string, unknown>;
type Row = (typeof fixture.graph.rows)[number];

const idle = {
  kind: "none",
  branch: "main",
  conflicted: [] as string[],
  recorded: [] as { path: string; recorded: number; edited: boolean }[],
  split: null as null | { hash: string; subject: string; message: string },
  done: 0,
  total: 0,
  trackedChanges: 0,
  untracked: 0,
  undo: null as string | null,
  redo: null as string | null,
  rewrote: null as string | null,
};

/** A few git commands as the backend would log them, one of them failed. */
function mockGitLog() {
  const now = Date.now();
  const repo = fixture.repo;
  const calls: [string, number, number | null, boolean, string][] = [
    ["status --porcelain=v2 -z --branch", 18, 0, false, ""],
    ["for-each-ref --format=%(refname) refs/heads refs/remotes", 9, 0, false, ""],
    ["ls-remote --heads origin", 412, 0, false, ""],
    ["fetch --prune origin", 1310, 0, true, "From https://***@github.com/demo/git-manager\n * [new branch] feature -> origin/feature"],
    ["switch feature", 64, 0, true, "Switched to branch 'feature'"],
    ["push origin feature", 2104, 1, true, "To https://github.com/demo/git-manager\n ! [rejected] feature -> feature (fetch first)\nerror: failed to push some refs"],
    ["log --format=%H%x1f%P -n 2000 --branches --remotes --tags", 141, 0, false, ""],
  ];
  const other: [string, number, number | null, boolean, string][] = [["fetch --prune origin", 880, 0, true, ""]];
  return [...other, ...calls].map(([args, durationMs, exitCode, changes, output], i) => ({
    startedMs: now - (calls.length + 1 - i) * 37_000,
    durationMs,
    repo: i < other.length ? "C:/Users/demo/other-repo" : repo,
    args,
    exitCode,
    changes,
    output,
  }));
}

/** The three commits of the demo's "mixed" branch, oldest first. */
function mixedCommits(): Row[] {
  const byHash = new Map(fixture.graph.rows.map((r) => [r.hash, r]));
  let row = fixture.graph.rows.find((r) => r.refs.some((l) => l.name === "mixed"));
  const out: Row[] = [];
  while (row && out.length < 3) {
    out.unshift(row);
    row = byHash.get(row.parents[0]);
  }
  return out;
}

/** Their subjects as a list, newest first, as a request's text and release notes have it. */
const mixedList = () => mixedCommits().reverse().map((c) => `- ${c.subject}`).join("\n");

/** What commands said about commits in the demo, by hash. */
const commandChecks: Record<string, unknown> = {};

/** Bisects the mainline from the first commit to the newest: halves what is left. */
function mockBisect(marks: { good: string[]; bad: string; skipped: string[] }) {
  const line: Row[] = [];
  const byHash = new Map(fixture.graph.rows.map((r) => [r.hash, r]));
  for (let row = byHash.get(fixture.branches.headHash as string); row; row = byHash.get(row.parents[0])) line.unshift(row);
  const at = (name: string) => line.findIndex((r) => r.hash.startsWith(name));
  const good = Math.max(0, ...marks.good.map(at));
  const bad = marks.bad === "HEAD" ? line.length - 1 : at(marks.bad);
  if (bad <= good) throw "The good commit is not before the bad one.";
  const left = line.slice(good + 1, bad);
  const open = left.filter((r) => !marks.skipped.includes(r.hash));
  const named = (r: Row | undefined) => (r ? { hash: r.hash, subject: r.subject } : null);
  return {
    good: marks.good.map((g) => line[at(g)]?.hash ?? line[0].hash), bad: line[bad].hash, skipped: marks.skipped,
    next: named(open[Math.floor(open.length / 2)]), left: left.length + 1, steps: Math.ceil(Math.log2(left.length + 1)),
    found: left.length ? null : named(line[bad]), suspects: open.length || !left.length ? [] : [...left, line[bad]].map(named),
  };
}

// The fixture was recorded before line counts existed; derive them here so the trees show counts.
type Section = { hunks: { lines: { kind: string }[] }[]; binary: boolean };
function countSection(sec: Section | undefined) {
  const c = { added: 0, deleted: 0 };
  for (const h of sec?.hunks ?? [])
    for (const l of h.lines) {
      if (l.kind === "+") c.added++;
      else if (l.kind === "-") c.deleted++;
    }
  return c;
}
/** Staging state per path, so ticking files in the demo sticks. */
const stagedNow = new Map<string, string>();
function statusWithLines() {
  const diffs = fixture.diffs as Record<string, { staged: Section; unstaged: Section }>;
  return fixture.status.map((plain) => {
    const f = { ...plain, staged: stagedNow.get(plain.path) ?? plain.staged };
    const d = diffs[f.path];
    if (!d) return { ...f, lines: null };
    const binary = d.staged.binary || d.unstaged.binary;
    const a = countSection(d.staged);
    const b = countSection(d.unstaged);
    return { ...f, lines: { added: a.added + b.added, deleted: a.deleted + b.deleted, binary, capped: false } };
  });
}
/** Stable pseudo counts per commit and path, so the demo looks the same on every load. */
function seed(text: string) {
  let h = 7;
  for (const ch of text) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
  return h;
}
function fakeLines(hash: string, f: { status: string; path: string }) {
  const n = seed(hash + f.path);
  if (f.status === "D") return { added: 0, deleted: 3 + (n % 40), binary: false, capped: false };
  if (f.status === "A") return { added: 3 + (n % 60), deleted: 0, binary: false, capped: false };
  if (f.status === "R") return { added: n % 3, deleted: n % 3, binary: false, capped: false };
  return { added: 1 + (n % 25), deleted: n % 12, binary: false, capped: false };
}
function detailWithLines(hash: string) {
  const d = (fixture.details as Record<string, { files: { status: string; path: string }[] }>)[hash];
  if (!d) return d;
  return { ...d, files: d.files.map((f) => ({ ...f, lines: fakeLines(hash, f) })) };
}
/** `?big`: a commit of 5,000 files that a partial clone has not downloaded, and long diffs. */
const bigDemo = new URLSearchParams(location.search).has("big");
let bigDownloaded = false;
const BIG_FILES = Array.from({ length: 5000 }, (_, i) => `src/part${String(i % 40).padStart(2, "0")}/file${i}.ts`);
const BIG_LINES = 48_231;

/** The first `lines` lines of a long all-added file, one of them very long. */
function bigSection(lines = 500) {
  const shown = Math.min(lines, BIG_LINES);
  const text = (i: number) => (i === 4 ? `const data = "${"x".repeat(1987)}` : `export const value${i} = compute(${i * 3}, "row ${i}");`);
  const list = Array.from({ length: shown }, (_, i) => ({ kind: "+", text: text(i), oldNo: null, newNo: i + 1, noNewline: false, cut: i === 4 ? 120_000 : 0 }));
  const hunk = { id: "big", header: `@@ -0,0 +1,${BIG_LINES} @@`, oldStart: 0, oldCount: 0, newStart: 1, newCount: BIG_LINES, lines: list };
  return { hunks: [hunk], binary: false, moreLines: BIG_LINES - shown };
}

function mockHealth(scheduled: boolean, tidied: boolean) {
  return {
    size: 412_000_000,
    loose: tidied ? 0 : 8213,
    packs: tidied ? 2 : 61,
    branches: 14,
    remoteBranches: 39,
    tags: 27,
    files: 5312,
    largestFiles: [
      { path: "assets/intro.mp4", bytes: 48_200_000 },
      { path: "src/dev/fixture.json", bytes: 1_310_000 },
      { path: "pnpm-lock.yaml", bytes: 412_000 },
    ],
    largestFolders: [
      { path: "assets", bytes: 61_000_000 },
      { path: "src", bytes: 4_100_000 },
      { path: "docs", bytes: 2_300_000 },
    ],
    unknown: bigDemo ? 212 : 0,
    commitGraph: tidied,
    fsmonitor: false,
    scheduled,
    untidy: !tidied,
    clone: { remote: "origin", shallowSince: null, filter: bigDemo ? "blob:none" : null, singleBranch: null, folders: null },
  };
}
let maintained = false;
let maintenanceScheduled = false;

function fakeCommitDiff(hash: string, path: string) {
  type Detail = { parents: string[]; files: { status: string; path: string; lines: { added: number; deleted: number } }[] };
  // A stash (not in the fixture): a few added lines.
  const d = (detailWithLines(hash) as unknown as Detail | undefined) ?? { parents: [], files: [{ status: "A", path, lines: { added: 4, deleted: 0 } }] };
  const f = d.files.find((x) => x.path === path);
  const lines: { kind: string; text: string; oldNo: number | null; newNo: number | null; noNewline: boolean }[] = [];
  const del = f?.lines.deleted ?? 0;
  const add = f?.lines.added ?? 0;
  const start = f?.status === "A" ? 0 : 12;
  let o = start || 1;
  let nn = start || 1;
  if (start) for (let i = 0; i < 3; i++) lines.push({ kind: " ", text: `  // context line ${o}`, oldNo: o++, newNo: nn++, noNewline: false });
  for (let i = 0; i < del; i++) lines.push({ kind: "-", text: `const old${i} = "${path}";`, oldNo: o++, newNo: null, noNewline: false });
  for (let i = 0; i < add; i++) lines.push({ kind: "+", text: `export const value${i} = ${i * 3}; // ${hash.slice(0, 7)}`, oldNo: null, newNo: nn++, noNewline: false });
  const hunks = lines.length
    ? [{ id: "h0", header: `@@ -${start || 0},${del + (start ? 3 : 0)} +${start || 1},${add + (start ? 3 : 0)} @@`, oldStart: start, oldCount: del, newStart: start || 1, newCount: add, lines }]
    : [];
  return { path, section: { hunks, binary: false, moreLines: 0 }, text: true, firstParent: d.parents.length > 1 ? d.parents[0] : null };
}

type MockStash = { hash: string; name: string; message: string; branch: string | null; time: number };

/** The commit a mock stash was made on: its branch's tip, else HEAD. */
function stashBase(s: MockStash): string {
  const tip = fixture.graph.rows.find((r) => r.refs.some((l) => l.kind !== "remote" && l.name === s.branch));
  return tip?.hash ?? (fixture.branches.headHash as string);
}

/**
 * The graph as the backend lays it out: folded merges, the "Uncommitted changes" row on top when
 * the work tree is dirty, and the rows of stashes and other worktrees above their base. `leaves`
 * says which commits and labels a hidden branch or "Only this branch" leaves.
 */
function mockGraph(folded: string[], stashes: MockStash[] | null, worktrees: WorktreeRow[], leaves: ReturnType<typeof mockScope>) {
  const head = fixture.branches.headHash as string;
  let commits: MockCommit[] = fixture.graph.rows.filter((r) => leaves.commit(r.hash)).map((r) => ({
    hash: r.hash,
    parents: r.parents,
    author: r.author,
    email: r.email,
    time: r.time,
    subject: r.subject,
    hasBody: r.hasBody,
    refs: r.refs.filter(leaves.label).map((l) => ({ ...l }) as RefLabel),
    stash: null,
  }));
  const hidden = fold(commits, new Set(folded));
  const counts = new Map<string, number>();
  const drop = new Set<number>();
  const foldedInto = new Map<string, string>();
  for (const [m, inside] of hidden) {
    counts.set(commits[m].hash, inside.length);
    for (const i of inside) {
      drop.add(i);
      foldedInto.set(commits[i].hash, commits[m].hash);
      commits[m].refs.push(...commits[i].refs.map((l) => ({ ...l, folded: true })));
    }
  }
  commits = commits.filter((_, i) => !drop.has(i));
  if (fixture.status.length)
    commits.unshift({ hash: "worktree", parents: [head], author: "", email: "", time: Math.floor(Date.now() / 1000), subject: "Uncommitted changes", hasBody: false, refs: [], stash: null });
  for (const s of stashes ?? []) {
    const base = stashBase(s);
    const shown = foldedInto.get(base) ?? base;
    const b = commits.findIndex((c) => c.hash === shown);
    if (b < 0) continue;
    let at = b;
    while (at > 0 && commits[at - 1].time < s.time && commits[at - 1].hash !== "worktree") at--;
    const message = s.message.replace(/^WIP on [^:]+: /, "");
    commits.splice(at, 0, { hash: s.hash, parents: [base], author: "", email: "", time: s.time, subject: message, hasBody: false, refs: [], stash: { name: s.name, branch: s.branch } });
    // The line goes to the row that is shown: the folding merge when its base is folded away.
    commits[at].parents = [shown];
  }
  for (const w of worktrees) {
    const shown = foldedInto.get(w.head) ?? w.head;
    const at = commits.findIndex((c) => c.hash === shown);
    if (at < 0) continue;
    commits.splice(at, 0, { hash: `worktree:${w.path}`, parents: [shown], author: "", email: "", time: commits[at].time, subject: w.name, hasBody: false, refs: [], stash: null, worktree: w });
  }
  const trunk = fixture.graph.rows.find((r) => r.refs.some((l) => l.kind !== "remote" && l.name === fixture.branches.defaultBranch))?.hash ?? null;
  const rows = layout(commits, trunk, counts);
  const maxCols = Math.max(1, ...rows.map((r) => Math.max(r.col, ...r.top.flat(), ...r.bottom.flat()) + 1));
  return { rows, maxCols, truncated: false };
}

/** What hidden branches, or "Only this branch" (main and origin/main in the demo), leave of the graph. */
function mockScope(hidden: string[], only: boolean) {
  const shown = (l: { name: string; kind: string }) => {
    if (l.kind === "tag") return true;
    if (only) return l.name === "main" || l.name === "origin/main" || l.name === "HEAD";
    return !hidden.includes(l.kind === "remote" ? `refs/remotes/${l.name}` : `refs/heads/${l.name}`) || l.kind === "head";
  };
  if (!only && !hidden.length) return { commit: () => true, label: shown };
  const byHash = new Map(fixture.graph.rows.map((r) => [r.hash, r]));
  const seen = new Set<string>();
  const stack = fixture.graph.rows.filter((r) => r.hash === fixture.branches.headHash || r.refs.some((l) => l.kind !== "tag" && shown(l))).map((r) => r.hash);
  while (stack.length) {
    const h = stack.pop()!;
    if (seen.has(h)) continue;
    seen.add(h);
    stack.push(...(byHash.get(h)?.parents ?? []));
  }
  return { commit: (hash: string) => seen.has(hash), label: shown };
}

/** What the backend finds wrong with a new branch's name (`before`: names made with it). */
function nameProblem(name: string, before: string[] = [], except: string | null = null): string | null {
  if (!name) return "Enter a name.";
  if (/\s|\.\.|[~^:?*[\\]|^-|\.lock$|\/$/.test(name)) return "Not a valid branch name (mock check).";
  const low = name.toLowerCase();
  const local = fixture.branches.branches.filter((b) => b.kind === "local" && b.branch !== except).map((b) => b.branch);
  for (const b of [...local, ...before]) {
    const other = b.toLowerCase();
    if (b === name) return before.includes(b) ? `${name} is used twice.` : `A branch named ${name} already exists.`;
    if (other === low) return `${b} already exists and differs only in case.`;
    if (low.startsWith(`${other}/`) || other.startsWith(`${low}/`)) return `${b} exists; a branch cannot be both a name and a folder of names.`;
  }
  return null;
}

/** Whether `hash` is reachable from `from` through the recorded parents. */
function reachable(hash: string, from: string): boolean {
  const byHash = new Map(fixture.graph.rows.map((r) => [r.hash, r]));
  const seen = new Set<string>();
  const stack = [from];
  while (stack.length) {
    const h = stack.pop()!;
    if (h === hash) return true;
    if (seen.has(h)) continue;
    seen.add(h);
    stack.push(...(byHash.get(h)?.parents ?? []));
  }
  return false;
}

function byParent(row: Row): Row {
  return fixture.graph.rows.find((r) => r.hash === row.parents[0]) ?? row;
}

const sleep = (ms: number) => new Promise((done) => setTimeout(done, ms));

/** Parts of work under way as the backend tells them: each takes so long, with percentages or without. */
async function mockParts(parts: readonly (readonly [string, number, boolean])[]) {
  for (const [part, ms, known] of parts)
    for (let percent = 0; percent <= 100; percent += 20) {
      if (known || !percent) await emit("work-progress", { type: "part", part, percent: known ? percent : null });
      await sleep(ms / 6);
    }
}

/** Work in steps, told by name first or only counted (a rebase). */
async function mockSteps(steps: { name: string; size: number }[], named = true) {
  if (named) await emit("work-progress", { type: "steps", steps });
  for (let done = 0; done < steps.length; done++) {
    await emit("work-progress", { type: "step", done, of: steps.length });
    await sleep(300 + 150 * Math.min(steps[done].size, 6));
  }
}

/** `?media=http://localhost:8123/`: a folder with a `list.json` of names like `clip.mp4`, and `clip.old.mp4` and `clip.new.mp4` for each. */
const media = new URLSearchParams(location.search).get("media");
/** See strange.ts. */
const strange = new URLSearchParams(location.search).get("strange");
const mediaFiles = async (): Promise<string[]> => (await fetch(`${media}list.json`)).json();
const mediaUrl = (path: string, which: string) => `${media}${path.replace(/(\.[^.]+)$/, `.${which}$1`)}`;
const mediaStatus = (path: string) => ({ path, oldPath: null, index: ".", worktree: "M", untracked: false, conflicted: false, staged: "none", lines: { added: 0, deleted: 0, binary: true, capped: false } });

export function installMockIpc() {
  const repo = { path: fixture.repo, name: "demo (mock)" };
  let op = { ...idle };
  let timelineUntracked = false;
  // `?partial` shows the demo repository as a shallow, blobless, single-branch, sparse clone.
  const partialDemo = new URLSearchParams(location.search).has("partial");
  const mockClone: { remote: string; shallowSince: string | null; filter: string | null; singleBranch: string | null; folders: string[] | null } = partialDemo
    ? { remote: "origin", shallowSince: "2025-03-02", filter: "blob:none", singleBranch: "main", folders: ["docs", "src"] }
    : { remote: "origin", shallowSince: null, filter: null, singleBranch: null, folders: null };
  let mockCancel = false;
  /** Runs a pretend command on a commit; one with "fail" fails on the second commit of the demo's stack. */
  async function mockCheck(hash: string, command: string, fails: boolean) {
    await emit("commit-check", { type: "started", hash });
    let output = "";
    for (const line of [`> ${command}`, " RUN  v4.0.0", " ✓ case 1", " ✓ case 2", fails ? " ✗ case 3: expected 2, got 1" : " 3 passed"]) {
      if (mockCancel) throw "Stopped.";
      output += `${line}\n`;
      await emit("commit-check", { type: "printed", hash, text: `${line}\n` });
      await sleep(150);
    }
    const check = { hash, state: fails ? "failed" : "passed", command, code: fails ? 1 : 0, seconds: 0.8, at: Math.floor(Date.now() / 1000), output, cached: false };
    commandChecks[hash] = check;
    await emit("commit-check", { type: "done", check });
    return check;
  }
  // `?gitlab` in the address shows the demo repository as a GitLab project.
  const gitlab = new URLSearchParams(location.search).has("gitlab");
  const forgeHost = gitlab ? "gitlab.com" : "github.com";
  const webUrl = `https://${forgeHost}/demo-user/demo`;
  /** Files attached in this session, by release id (the draft v0.4.0 starts empty). */
  const attached: Record<number, { id: number; name: string; size: number | null; downloads: number | null; url: string }[]> = {};
  let nextFileId = 100;
  /** Titles and notes saved in this session, by tag. */
  const editedText: Record<string, { name: string; notes: string; prerelease: boolean }> = {};
  const mockName = (p: string) => p.split(/[\\/]/).pop() ?? p;
  const mockSize = (p: string) => (mockName(p).endsWith(".exe") ? 6_420_118 : mockName(p).endsWith(".dmg") ? 9_870_331 : 48_211);
  // `?release-files` starts the draft v0.4.0 with its build already attached.
  if (new URLSearchParams(location.search).has("release-files"))
    attached[3] = ["git-manager_0.4.0_x64-setup.exe", "git-manager_0.4.0_aarch64.dmg", "SHA256SUMS"].map((name) => ({
      id: nextFileId++,
      name,
      size: name === "SHA256SUMS" ? 196 : mockSize(name),
      downloads: 0,
      url: `${webUrl}/releases/download/v0.4.0/${name}`,
    }));
  let profiles = [
    { id: "p1", label: "Personal", name: "Demo User", email: "demo@example.invalid", login: "demo-user", host: forgeHost },
    { id: "p2", label: "Work", name: "Demo User", email: "demo@work.example.invalid", login: "demo-work", host: forgeHost },
    { id: "p3", label: "Club", name: "Demo User", email: "demo@club.example.invalid", login: "demo-user", host: gitlab ? "github.com" : "gitlab.com" },
  ];
  let inUse = "p1";
  let loginHost = "github.com";
  let loginCancelled = false;
  const signedOut = new Set<string>();
  // A second repository without any remote, to show Publish.
  const scratch = { path: "C:/demo/scratch", name: "scratch (mock)" };
  let repoList = [repo, scratch];
  // Parent branches, three levels deep, to show the nested sidebar.
  let parents: Record<string, string> = { "projects-search": "mixed", "sliding-underline": "mixed", "prideflag-copy": "sliding-underline" };
  const branchOffSet = new Map<string, boolean>();
  const branchOff = () =>
    (fixture.branches.branches as { kind: string; branch: string }[])
      .filter((b) => b.kind === "local")
      .map((b) => b.branch)
      .filter((b) => branchOffSet.get(b) ?? true);
  const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
  const avatarSvg = (login: string) => {
    const hue = [...login].reduce((h, c) => h + c.charCodeAt(0) * 37, 0) % 360;
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48"><rect width="48" height="48" fill="hsl(${hue} 55% 55%)"/><circle cx="24" cy="19" r="9" fill="white" opacity="0.9"/><rect x="10" y="31" width="28" height="17" rx="8" fill="white" opacity="0.9"/></svg>`;
    return `data:image/svg+xml;base64,${btoa(svg)}`;
  };
  const hour = 3600;
  const t0 = Math.floor(Date.now() / 1000);
  let remotes = [
    { name: "origin", url: "https://github.com/demo-user/demo.git", main: true, branches: 3, trackedBy: ["main"] },
    { name: "backup", url: "ssh://git@nas.example.invalid/demo.git", main: false, branches: 1, trackedBy: [] as string[] },
  ];
  let stashes = [
    { hash: "5a5h0000000000000000000000000000000000a1", name: "stash@{0}", message: "Try a denser footer", branch: "sliding-underline", time: t0 - 5 * hour },
    { hash: "5a5h0000000000000000000000000000000000a2", name: "stash@{1}", message: "WIP on main: 444b330 Add project search", branch: "main", time: t0 - 50 * hour },
  ];
  const renumber = () => (stashes = stashes.map((x, i) => ({ ...x, name: `stash@{${i}}` })));
  const line = (kind: string, text: string, oldNo: number | null, newNo: number | null) => ({ kind, text, oldNo, newNo, noNewline: false });
  // M15: blocks per symbol with line ids, the reason for each placement.
  let lineNo = 0;
  const block = (
    id: string,
    path: string,
    symbol: string,
    label: string,
    kind: string,
    lines: ReturnType<typeof line>[],
    extra: Record<string, unknown> = {},
  ) => ({
    id, path, status: "modified", whole: false, symbol, label, kind,
    lines: lines.map((l) => ({ id: `${id}-l${lineNo++}`, kind: l.kind, text: l.text, oldNo: l.oldNo, newNo: l.newNo })),
    moreLines: 0, added: lines.filter((l) => l.kind === "+").length, removed: lines.filter((l) => l.kind === "-").length,
    defines: [] as string[], uses: [] as { name: string; by: string[] }[], reason: "",
    ...extra,
  });
  const splitUnits = [
    block("u-readme", "readme.md", "deleted file", "deleted", "docs",
      [line("-", "# Demo", 1, null), line("-", "", 2, null), line("-", "A small demo repository.", 3, null)],
      { status: "deleted", reason: "Documentation." }),
    block("u-helper", "src/helper.ts", "new file", "helper (new)", "code",
      [line("+", "export function helper(s: string) {", null, 1), line("+", "  return s.toLowerCase();", null, 2), line("+", "}", null, 3)],
      { status: "added", defines: ["helper"], reason: "Adds helper, used in search.ts." }),
    block("u-search-imports", "src/search.ts", "imports", "imports for search", "code",
      [line("+", "import { helper } from './helper';", null, 1)],
      { reason: "Imports for search." }),
    block("u-search", "src/search.ts", "search", "search", "code",
      [line("-", "  return items.filter((i) => i.includes(q));", 12, null), line("+", "  return items.filter((i) => helper(i).includes(helper(q)));", null, 13)],
      { uses: [{ name: "helper", by: ["u-helper"] }], reason: "Uses helper from helper.ts." }),
    block("u-highlight", "src/search.ts", "highlightMatch", "highlightMatch (new)", "code",
      [line("+", "", null, 15), line("+", "export function highlightMatch(s: string, q: string) {", null, 16), line("+", "  const at = s.toLowerCase().indexOf(q.toLowerCase());", null, 17), line("+", "  if (at < 0) return s;", null, 18), line("+", "  return `${s.slice(0, at)}<mark>${s.slice(at, at + q.length)}</mark>${s.slice(at + q.length)}`;", null, 19), line("+", "}", null, 20)],
      { defines: ["highlightMatch"], reason: "No link to other changes found. Same file as search." }),
    block("u-case", "src/search.ts", "CASE", "CASE (new)", "code",
      [line("+", "// Matches are case-insensitive.", null, 30), line("+", "export const CASE = false;", null, 31)],
      { defines: ["CASE"], reason: "No link to other changes found. Same file as search." }),
    block("u-fmt", "src/footer.css", ".footer", ".footer", "format",
      [line("-", ".footer{color:red}", 4, null), line("+", ".footer {", null, 4), line("+", "  color: red;", null, 5), line("+", "}", null, 6)],
      { reason: "Formatting only." }),
  ];

  /** The newest commits of main, for Absorb: the first five are not pushed in the demo. */
  const absorbCommits = () =>
    fixture.graph.rows.slice(0, 7).map((r) => ({ hash: r.hash, subject: r.subject, author: r.author, time: r.time, merge: r.parents.length > 1 }));

  // M49: recorded conflict resolutions. `?recorded` opens in a rebase that used two of them.
  let recordings = [
    {
      id: "r1", path: "src/search.ts" as string | null, recorded: t0 - 42 * 24 * hour, more: 0,
      diff: ["@@ -11,9 +11,5 @@", " export function search(items: string[], q: string) {", "-<<<<<<<", "-  return items.filter((i) => i.includes(q));", "-=======", "-  return items.filter((i) => i.startsWith(q));", "->>>>>>>", "+  return items.filter((i) => i.toLowerCase().includes(q));", " }"],
    },
    { id: "r2", path: "src/footer.css", recorded: t0 - 26 * hour, more: 0, diff: ["@@ -1,6 +1,2 @@", " .footer {", "-<<<<<<<", "-  color: red;", "-=======", "-  color: blue;", "->>>>>>>", "+  color: teal;"] },
    { id: "r3", path: null, recorded: t0 - 58 * 24 * hour, more: 12, diff: ["@@ -1,5 +1 @@", "-<<<<<<<", "-a", "-=======", "-b", "->>>>>>>", "+c"] },
  ];

  if (new URLSearchParams(location.search).has("recorded"))
    op = {
      ...idle, kind: "rebase", done: 2, total: 3, conflicted: ["src/search.ts", "src/footer.css"],
      recorded: recordings.slice(0, 2).map((r, i) => ({ path: r.path!, recorded: r.recorded, edited: i === 1 })),
    };

  /** The new helper and what uses it, one commit in the demo data. */
  const HELPER_UNITS = ["u-helper", "u-search-imports", "u-search"];

  /** The message for some blocks and lines: one writer for Suggest, Commit and the split sheet. */
  function planMessage(ids: string[]): { summary: string; description: string } {
    const touched = splitUnits.filter((u) => ids.includes(u.id) || u.lines.some((l) => ids.includes(l.id)));
    const told = touched.map((u) => u.id).sort().join();
    if (told === "u-fmt") return { summary: "Format footer.css", description: "" };
    if (told === "u-readme") return { summary: "Remove readme.md", description: "" };
    if (told === [...HELPER_UNITS].sort().join())
      return { summary: "Add helper and use it in search", description: "- src/helper.ts: new file with helper\n- src/search.ts: search calls helper(q)" };
    const names = [...new Set(touched.map((u) => u.path.split("/").pop()))];
    return {
      summary: names.length === 1 ? `Update ${names[0]}` : `Update ${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`,
      description: touched.length > 1 ? touched.map((u) => `- ${u.path}: ${u.label}`).join("\n") : "",
    };
  }
  // M14: a drip-feed in progress, one failed push, one finished commit.
  const qItem = (id: string, label: string, due: number, state: string, extra: Record<string, unknown> = {}) => ({
    id, repo: "C:/demo/work", label, due, created: t0 - 3 * hour, state, message: null as string | null,
    started: null, finished: null as number | null, group: null as string | null, step: null as number | null, steps: null as number | null,
    action: { type: "push", branch: "sliding-underline", remote: "origin", expect: "abc", commit: null },
    ...extra,
  });
  let queueItems = [
    qItem("q1", "Push 2 of 3 of sliding-underline to origin: 3dd4259 Add a sliding underline", t0 + 2 * hour, "pending", { group: "g1", step: 2, steps: 3 }),
    qItem("q2", "Push 3 of 3 of sliding-underline to origin: 8316151 React to clicks", t0 + 26 * hour, "pending", { group: "g1", step: 3, steps: 3 }),
    qItem("q3", "Push projects-search to origin", t0 - hour, "failed", {
      finished: t0 - hour, message: "projects-search has changed since this was scheduled (it was at 4a3c341, now 9f1e2d0). Schedule it again.",
    }),
    qItem("q4", "Commit on main: Tidy the footer links", t0 - 5 * hour, "done", {
      finished: t0 - 5 * hour, message: "Committed 72ae107 on main.",
      action: { type: "commit", branch: "main", message: "Tidy the footer links", tree: "t", parent: "p" },
    }),
    qItem("q5", "Push 1 of 3 of sliding-underline to origin: bb75c52 Underline markup", t0 - 2 * hour, "done", {
      finished: t0 - 2 * hour, message: "Pushed bb75c52 to origin/sliding-underline.", group: "g1", step: 1, steps: 3,
    }),
  ];
  const queueState = () => ({ items: [...queueItems], scheduler: { supported: true, active: queueItems.some((i) => i.state === "pending"), error: null } });
  // Uncommitted changes block switching branches until they are stashed.
  let dirty = true;
  let settings = {
    staleDays: 90,
    refreshOnFocus: true,
    githubOnFocus: true,
    fetchMinutes: 10,
    archiveDays: 30,
    theme: "system",
    palette: "classic" as Settings["palette"],
    colorVision: "usual" as Settings["colorVision"],
    laneShapes: false,
    highContrast: false,
    textScale: 100,
    ownDisplay: [] as Settings["ownDisplay"],
    sounds: true,
    density: "normal" as Settings["density"],
    ide: null as null | { id: string; name: string; path: string | null; command: string | null },
    repoIde: {} as Record<string, { id: string; name: string; path: string | null; command: string | null }>,
    repoBranching: {} as Settings["repoBranching"],
    repoCommand: {} as Settings["repoCommand"],
    authorPictures: true,
    graphStashes: true,
    logLevel: "" as Settings["logLevel"],
    forgeHosts: {} as Settings["forgeHosts"],
    offerReports: true,
    checkUpdates: true,
    askAtStartup: true,
    releaseChannel: "" as Settings["releaseChannel"],
    supportRequests: false,
    supportCommits: false,
    zoom: 1,
  };
  // A rough copy of the backend's naming rule (branching.rs), enough for the mock.
  const VERBS: Record<string, string> = { add: "feat", fix: "fix", update: "chore", bump: "chore", document: "docs", test: "test", refactor: "refactor", rename: "refactor", tweak: "feat" };
  const STOP = new Set(["a", "an", "the", "to", "of", "in", "on", "for", "and", "with", "from"]);
  const branchName = (repoPath: string, subject: string, pattern?: string, words?: number) => {
    const b = branchingFor(settings as unknown as Settings, repoPath);
    const parts = subject.toLowerCase().split(/[^a-z0-9.]+/).filter(Boolean);
    const type = /readme|\.md$/.test(subject.toLowerCase()) ? "docs" : (VERBS[parts[0]] ?? "feat");
    const max = (words ?? b.words) || 4;
    const name = parts.slice(VERBS[parts[0]] ? 1 : 0).filter((w) => !STOP.has(w)).slice(0, max).join("-").replace(/\./g, "-") || "change";
    return ((pattern ?? b.pattern) || "{type}/{name}").replace("{type}", type).replace("{name}", name);
  };
  const yesterday = () => {
    const d = new Date();
    d.setDate(d.getDate() - 1);
    return d;
  };
  const ides = [
    { id: "webstorm", name: "WebStorm", kind: "jetBrains", version: "2026.2.3", path: "C:/Program Files/JetBrains/WebStorm 2026.2.3/bin/webstorm64.exe" },
    { id: "pycharm", name: "PyCharm", kind: "jetBrains", version: "2026.3", path: "C:/Program Files/JetBrains/PyCharm 2026.3/bin/pycharm64.exe" },
    { id: "vscode", name: "VS Code", kind: "vsCode", version: "1.146.0", path: "C:/Users/demo/AppData/Local/Programs/Microsoft VS Code/Code.exe" },
  ];
  const resolve = (repoPath: string) => {
    const own = settings.repoIde[repoPath];
    if (own) return { choice: own, source: "repo" };
    if (settings.ide) return { choice: settings.ide, source: "default" };
    const w = ides[0];
    return { choice: { id: w.id, name: w.name, path: w.path, command: null }, source: "detected" };
  };
  const identity = () => {
    const p = profiles.find((x) => x.id === inUse);
    const set = (value: string | undefined) => ({ value: value ?? null, scope: value ? "local" : null });
    return { name: set(p?.name), email: set(p?.email), login: set(p?.login || undefined), host: forgeHost, profile: p?.id ?? null };
  };
  /** A pipeline run that started `ago` seconds ago and took `took` seconds (0: still running). */
  const mockRun = (number: number, name: string, branch: string, sha: string, state: string, ago: number, took: number) => {
    const start = Date.now() - ago * 1000;
    return {
      id: 9000 + number,
      number,
      name,
      branch,
      sha,
      state,
      url: `${webUrl}/actions/runs/${9000 + number}`,
      startedAt: new Date(start).toISOString(),
      updatedAt: new Date(took ? start + took * 1000 : Date.now()).toISOString(),
    };
  };
  const checks = (state: string, passed: number, failed: number, pending: number) => ({
    state,
    passed,
    failed,
    pending,
    url: "https://github.com/demo-user/demo/actions",
  });
  /** Two tags on the oldest commits of the demo history. */
  const mockTags = () => {
    const rows = fixture.graph.rows;
    const at = (i: number) => rows[Math.max(0, rows.length - i)];
    return [
      { name: "v0.2.0", hash: at(3).hash, date: at(3).time, annotated: true },
      { name: "v0.1.0", hash: at(1).hash, date: at(1).time, annotated: false },
    ];
  };
  /** `?signedout`: becomes true once Sign in was clicked. */
  let signedIn = false;
  /** `?locked`: becomes true once Remove lock file was clicked. */
  let lockRemoved = false;
  /**
   * The reads that the app saves between runs, with their versions as the backend counts them.
   * With `?saved` opening a repository shows an earlier state first (no uncommitted changes, no
   * stashes), and the true one follows after a second.
   */
  const SAVED: Record<string, string> = {
    list_branches: "branches",
    load_graph: "graph",
    working_status: "status",
    operation_state: "operation",
    stash_list: "stashes",
  };
  const older = new URLSearchParams(location.search).has("saved");
  /** The version of each read's answer, and the answer it is of. */
  const versions = new Map<string, { version: number; text: string }>();
  let looks = 0;
  /** Asks for every part again; a part that is different gets the next version. */
  const look = async (repo: unknown) => {
    const found: Record<string, number> = {};
    for (const cmd of Object.keys(SAVED)) {
      // The work tree row's time is now, and the graph's key never repeats: neither is a change.
      const text = JSON.stringify(await answer(cmd, { repo, stashes: true, folded: [] }), (k, v) => (k === "time" || k === "key" ? undefined : v));
      const before = versions.get(cmd);
      if (before?.text !== text) versions.set(cmd, { version: (before?.version ?? 1) + 1, text });
      found[SAVED[cmd]] = versions.get(cmd)!.version;
    }
    return { look: ++looks, versions: found };
  };
  const saved = (cmd: string, a: Args, value: unknown) => {
    if (a.since !== 0 || !older) return { version: versions.get(cmd)?.version ?? 2, stale: a.since === 0, value };
    const earlier = cmd === "working_status" || cmd === "stash_list";
    return { version: earlier ? 1 : 2, stale: true, value: earlier ? [] : value };
  };
  let latest: Awaited<ReturnType<typeof look>> | null = null;
  /** The open repository, whose changes are told as the backend does: after every command that is none of its reads. */
  let watched: unknown = null;
  let telling: ReturnType<typeof setTimeout> | undefined;
  const tell = () => {
    clearTimeout(telling);
    telling = setTimeout(async () => {
      if (!watched) return;
      const before = JSON.stringify(latest?.versions);
      latest = await look(watched);
      if (JSON.stringify(latest.versions) !== before) void emit("state-changed", { repo: watched, ...latest });
    }, 50);
  };
  const answer = async (cmd: string, args?: unknown): Promise<unknown> => {
    const a = (args ?? {}) as Args;
    switch (cmd) {
      // `?fresh`: a first start, with no repositories and no accounts.
      case "list_repos":
        return new URLSearchParams(location.search).has("fresh") ? [] : repoList;
      case "add_repo": {
        const path = String(a.path).trim();
        if (/missing/.test(path)) throw `${path} does not exist.`;
        const entry = repoList.find((r) => r.path === path) ?? { path, name: path.split(/[\\/]/).pop() ?? path };
        if (!repoList.includes(entry)) repoList = [...repoList, entry];
        return { repos: repoList, entry };
      }
      case "remove_repo":
        repoList = repoList.filter((r) => r.path !== a.path);
        return repoList;
      case "repo_details": {
        const own = a.repo === repo.path;
        const people = ["demo-user", "demo-work", "demo-kim"].map((login) => ({ name: login, email: `${login}@example.invalid`, login }));
        return {
          forge: own ? { kind: gitlab ? "gitlab" : "github", host: forgeHost, owner: "demo-user", name: "demo", remote: "origin", webUrl } : null,
          contributors: own ? people : [{ name: "Demo User", email: "demo@example.invalid", login: null }],
          contributorCount: own ? 7 : 1,
          edited: own ? t0 - 26 * hour : t0 - 300,
          worktrees: own ? [{ path: `${repo.path}-sliding-underline`, name: `${repo.path.split(/[\\/]/).pop()}-sliding-underline`, branch: "sliding-underline" }] : [],
        };
      }
      case "list_branches":
        if (a.repo === repo.path) {
          // With a time-boxed layout, yesterday's period branch is still open (to show Close).
          const layout = branchingFor(settings as unknown as Settings, repo.path).layout;
          const main = fixture.branches.branches[0];
          const extra: (Omit<typeof main, "upstream" | "remote"> & { upstream: string | null; remote: string | null })[] =
            layout.kind === "timeboxed" && layout.period
              ? [{ ...main, branch: periodName(layout.period, layout, yesterday()), upstream: null, ahead: 0, behind: 0, isHead: false, merged: false, hash: "c0ffee00c0ffee00c0ffee00c0ffee00c0ffee00" }]
              : [];
          // `?folders` adds branch names with slashes, to see them grouped into folders.
          if (new URLSearchParams(location.search).has("folders")) {
            for (const name of ["feat/search", "feat/ui/underline", "feat/ui/flag", "fix/footer"]) {
              // feat/search tracks origin/feat/search and is behind it, to show Pull without switching.
              const tracked = name === "feat/search";
              extra.push({ ...main, branch: name, name, fullRef: `refs/heads/${name}`, upstream: tracked ? `origin/${name}` : null, ahead: 0, behind: tracked ? 3 : 0, isHead: false, merged: false });
            }
            const origin = fixture.branches.branches.find((b) => b.kind === "remote")!;
            for (const name of ["feat/search", "release/1.0", "release/1.1"]) {
              extra.push({ ...origin, branch: name, name: `origin/${name}`, fullRef: `refs/remotes/origin/${name}` });
            }
          }
          const own = branchingFor(settings as unknown as Settings, repo.path).defaultBranch;
          return {
            ...fixture.branches,
            branches: [...fixture.branches.branches, ...extra],
            defaultBranch: own || fixture.branches.defaultBranch,
            defaultSource: own ? "setting" : "origin/HEAD",
            parents: { ...parents },
            branchOff: branchOff(),
            recent: ["main", "sliding-underline", "mixed", "projects-search"],
            tags: mockTags(),
            detachedWork: 0,
          };
        }
        {
          // The second repository has the feature branch "mixed" checked out.
          const local = (fixture.branches.branches as { kind: string; branch: string; hash: string }[])
            .filter((b) => b.kind !== "remote")
            .map((b) => ({ ...b, upstream: null, ahead: 0, behind: 0, isHead: b.branch === "mixed" }));
          return {
            ...fixture.branches,
            branches: local,
            defaultRemoteBranch: null,
            defaultSource: "name",
            head: "mixed",
            headHash: local.find((b) => b.branch === "mixed")?.hash ?? null,
            parents: {},
            branchOff: [],
            recent: ["mixed", "main"],
            tags: [],
            detachedWork: 0,
          };
        }
      case "list_worktrees": {
        const parent = repo.path.replace(/[\\/][^\\/]+$/, "");
        const head = fixture.branches.branches[0];
        const side = fixture.branches.branches.find((b) => b.branch === "sliding-underline") ?? head;
        if (a.repo !== repo.path && !String(a.repo).startsWith(`${repo.path}-`)) return [];
        return [
          { path: repo.path, name: repo.path.split(/[\\/]/).pop(), branch: head.branch, head: head.hash, main: true, current: a.repo === repo.path, bare: false, locked: null, missing: false, changes: fixture.status.length },
          { path: `${repo.path}-sliding-underline`, name: `${repo.path.split(/[\\/]/).pop()}-sliding-underline`, branch: side.branch, head: side.hash, main: false, current: a.repo === `${repo.path}-sliding-underline`, bare: false, locked: null, missing: false, changes: 2 },
          { path: `${parent}/hotfix-old`, name: "hotfix-old", branch: null, head: head.hash, main: false, current: false, bare: false, locked: null, missing: true, changes: null },
        ];
      }
      case "run_on_commit": {
        console.info(cmd, a);
        mockCancel = false;
        const command = String(a.command);
        const fails = command.includes("fail");
        const files = command.includes("{test}") ? ["src/toolbar.test.ts", "src/underline.test.ts", "src/menu.test.ts"] : [""];
        let output = "";
        for (const [i, file] of files.entries())
          for (const line of [`> ${command.replace("{test}", file)}`, "", " RUN  v4.0.0", ...Array.from({ length: 8 }, (_, n) => ` ✓ case ${n + 1}`), fails ? " ✗ case 9: expected 2, got 1" : " 8 passed"]) {
            if (mockCancel) throw "Stopped.";
            output += `${line}\n`;
            await emit("run-progress", { text: `${line}\n`, test: file ? i + 1 : 0, tests: file ? files.length : 0 });
            await sleep(120);
          }
        return { passed: !fails, code: fails ? 1 : 0, seconds: files.length * 1.4, output, failed: fails && files[0] ? files : [], covered: files[0] ? files.length : 0 };
      }
      case "check_commits": {
        console.info(cmd, a);
        mockCancel = false;
        const command = String(a.command);
        const done = [];
        for (const [i, hash] of (a.commits as string[]).entries()) done.push(await mockCheck(hash, command, i === 1 && command.includes("fail")));
        return done;
      }
      case "bisect_step":
        return mockBisect(a.marks as Parameters<typeof mockBisect>[0]);
      case "bisect_run": {
        console.info(cmd, a);
        mockCancel = false;
        let step = mockBisect(a.marks as Parameters<typeof mockBisect>[0]);
        while (step.next) {
          const { hash } = step.next;
          const { state } = await mockCheck(hash, String(a.command), hash === fixture.branches.headHash || step.left < 5);
          step = mockBisect(state === "failed" ? { ...step, bad: hash } : { ...step, good: [...step.good, hash] });
        }
        return step;
      }
      case "bisect_files":
        return "C:/demo/runs/work";
      case "stack_fits": {
        const fit = (branch: string, state: string, more = {}) => ({ branch, base: "main", state, subject: "", files: [], below: null, ...more });
        return [
          fit("mixed", "conflicts", { subject: "Helper plus footer fix", files: ["src/footer.css", "src/helper.ts"] }),
          fit("feat/search", "landed"),
          fit("feat/ui/underline", "clean"),
          fit("feat/ui/flag", "waits", { below: "mixed" }),
        ];
      }
      case "stack_commits":
        return mixedCommits().map((c, i) => ({ hash: c.hash, subject: c.subject, branch: i ? "mixed" : "search-box" }));
      case "stack_checks": {
        const some = mixedCommits().some((c) => commandChecks[c.hash]);
        return { checks: { ...commandChecks }, untested: some ? mixedCommits().map((c) => c.hash).filter((h) => !commandChecks[h]) : [] };
      }
      case "sync_stack_preview": {
        await sleep(400);
        const plan = (branch: string, onto: string, what: string, more = {}) => ({
          branch, onto, plan: what, receipt: null, subject: "", because: [], below: null, checkedOut: false, push: null, request: null, requestBase: null, ...more,
        });
        const commits = mixedCommits().map((c) => ({ hash: c.hash, subject: c.subject, fate: "rewritten" }));
        const receipt = { branch: "mixed", onto: fixture.branches.headHash, ontoSubject: "Add project search", kept: 0, commits, pushed: 3, leftBehind: ["v0.2.0"] };
        return {
          base: "main", onto: "origin/main", pulled: 2, baseDiverged: false, basis: "demo", offline: null,
          branches: [
            plan("search-box", "main", "landed"),
            plan("mixed", "main", "rebased", { receipt, checkedOut: true, push: "origin/mixed", request: 12, requestBase: "main" }),
            plan("footer-links", "mixed", "conflicts", { subject: "Move the footer links", because: ["src/footer.css", "src/links.ts"] }),
            plan("footer-icons", "footer-links", "waits", { below: "footer-links" }),
          ],
        };
      }
      case "sync_stack":
        console.info(cmd, a);
        await mockParts([["move", 500, false], ...(a.push ? ([["prepare", 200, true], ["send", 1200, true], ["remote", 500, true], ["requests", 700, false]] as const) : [])]);
        await sleep(500);
        return { message: "Synced the stack: rebased mixed, archived search-box.", problems: [] };
      case "stack_requests":
        await sleep(300);
        return {
          kind: "github", problem: null,
          requests: [
            { branch: "search-box", base: "main", number: 11, url: "https://github.com/demo/work/pull/11", baseNow: null, title: "Search box using helper", body: "", commits: 1, push: false },
            { branch: "mixed", base: "search-box", number: null, url: null, baseNow: null, title: "Underline tweak", body: mixedList(), commits: 2, push: true },
          ],
        };
      case "open_stack_requests":
        console.info(cmd, a);
        await sleep(500);
        return { message: "Opened #12 into search-box.", problems: [] };
      case "judge_command": {
        // Roughly what services/runs/guard.rs says.
        const command = String(a.command);
        if (/\brm\s+-\w*r/.test(command))
          return { verdict: "refused", why: "Git Manager does not run rm: it deletes whole folders, and they do not go to the trash. If you are sure, use a terminal." };
        return { verdict: /^(ls|cat|echo|git (log|status|diff|show))\b[^&|;>]*$/.test(command) ? "reads" : "asks", why: "" };
      }
      case "stop_run":
        mockCancel = true;
        return null;
      case "delete_run_folder":
        return "Deleted the folder commands run in.";
      case "worktree_changes":
        return [" M src/App.vue", "?? notes.txt"];
      case "worktree_default_path":
        return `${repo.path}-${String(a.name).replace(/[^\w.-]+/g, "-")}`;
      case "add_worktree":
        await sleep(300);
        return `Made a worktree in ${a.path}.`;
      case "remove_worktree":
        return `Removed the worktree ${a.path}.`;
      case "prune_worktrees":
        return "Forgot worktrees whose folders were gone.";
      case "remote_tags":
      case "refresh_remote_tags": {
        if (cmd === "refresh_remote_tags") await sleep(600);
        const [v2, v1] = mockTags();
        return {
          remotes: { origin: { [v1.name]: v1.hash, "v0.3.0": "f00df00df00df00df00df00df00df00df00df00d" } },
          local: { [v1.name]: v1.hash, [v2.name]: v2.hash },
          checked: Math.floor(Date.now() / 1000) - 300,
          errors: {},
        };
      }
      case "tag_name_problem":
        return mockTags().some((x) => x.name === a.name) ? `A tag named ${a.name} already exists.` : null;
      case "create_tag":
        return `Tagged ${String(a.target).slice(0, 7)} as ${a.name}.`;
      case "delete_tag":
        return `Deleted the tag ${a.name}.`;
      case "push_tag":
        return `Pushed the tag ${a.name} to ${a.remote}.`;
      case "push_all_tags":
        return `Pushed the tags to ${a.remote}.`;
      case "delete_remote_tag":
        return `Deleted the tag ${a.name} on ${a.remote}.`;
      // `?login=<code>` fails every sign-in with that problem; `?login=token` has no browser login.
      case "login_platforms": {
        const ready = new URLSearchParams(location.search).get("login") !== "token";
        return [
          { id: "github", label: "GitHub", host: "github.com", ready },
          { id: "gitlab", label: "GitLab", host: "gitlab.com", ready },
          { id: "bitbucket", label: "Bitbucket", host: "bitbucket.org", ready: false },
          { id: "azure", label: "Azure DevOps", host: "dev.azure.com", ready: false },
          { id: "codeberg", label: "Codeberg", host: "codeberg.org", ready: false },
          { id: "gitea", label: "Gitea", host: "gitea.com", ready: false },
        ];
      }
      case "start_login":
        loginHost = a.host as string;
        return { id: 1, url: `https://${loginHost}/login/device`, code: loginHost === "github.com" ? "ABCD-1234" : null };
      case "cancel_login":
        loginCancelled = true;
        return null;
      case "finish_login":
      case "token_login": {
        loginCancelled = false;
        for (let i = 0; i < 40 && !loginCancelled; i++) await sleep(100);
        const problem = loginCancelled ? "cancelled" : new URLSearchParams(location.search).get("login");
        if (problem && problem !== "token") throw `login-${problem}: What the platform said.`;
        const host = (a.host as string) || loginHost;
        signedOut.delete(`${host}/demo-new`);
        return { host, login: "demo-new", name: "Demo New", noreply: `demo-new@users.noreply.${host}`, emails: ["demo.new@example.invalid"] };
      }
      case "sign_out":
        await sleep(150);
        signedOut.add(`${a.host}/${a.login}`);
        return null;
      case "signed_in_profiles":
        return profiles.filter((p) => p.login && !signedOut.has(`${p.host}/${p.login}`)).map((p) => p.id);
      case "add_forge_account":
        await sleep(900);
        return {
          host: (a.host as string) || "github.com",
          login: (a.login as string) || "demo-new",
          name: "Demo New",
          noreply: `4242+${(a.login as string) || "demo-new"}@users.noreply.github.com`,
          emails: ["demo.new@example.invalid"],
        };
      case "author_logins":
        return Object.fromEntries((a.rows as [string, string][]).map(([, email]) => [email.toLowerCase(), { host: forgeHost, login: "demo-user" }]));
      case "forge_avatar":
        return (a.login as string).startsWith("demo") ? avatarSvg(a.login as string) : null;
      case "gitignore_templates":
        await sleep(200);
        return ["Go", "Node", "Python", "Rust", "VisualStudio"];
      case "create_repo": {
        console.info(cmd, a);
        const entry = { path: `${(a.parent as string).replace(/[\\/]+$/, "")}/${a.name}`, name: a.name as string };
        repoList = [...repoList, entry];
        return { repos: repoList, entry };
      }
      case "remote_repos":
        await sleep(500);
        return {
          repos: [
            { host: "github.com", fullName: "demo-user/card", cloneUrl: "https://github.com/demo-user/card.git", description: "Personal site", private: false, fork: false, pushedAt: new Date(Date.now() - 2 * 864e5).toISOString(), account: "demo-user", size: 2_400_000 },
            { host: "github.com", fullName: "demo-user/git-manager", cloneUrl: "https://github.com/demo-user/git-manager.git", description: "Desktop Git manager", private: true, fork: false, pushedAt: new Date(Date.now() - 5 * 864e5).toISOString(), account: "demo-user", size: 1_480_000_000 },
            { host: "github.com", fullName: "demo-org/radial-menu", cloneUrl: "https://github.com/demo-org/radial-menu.git", description: "Radial menu for Vue, React and Svelte", private: false, fork: false, pushedAt: new Date(Date.now() - 40 * 864e5).toISOString(), account: "demo-work" },
            { host: "github.com", fullName: "demo-work/upstream-lib", cloneUrl: "https://github.com/demo-work/upstream-lib.git", description: "", private: false, fork: true, pushedAt: new Date(Date.now() - 400 * 864e5).toISOString(), account: "demo-work" },
          ],
          errors: [],
        };
      case "clone_repo": {
        console.info(cmd, a);
        mockCancel = false;
        for (const phase of ["Counting objects", "Receiving objects", "Resolving deltas", "Updating files"])
          for (let pct = 0; pct <= 100; pct += 10) {
            if (mockCancel) throw "Stopped.";
            await emit("clone-progress", { phase, percent: pct });
            await sleep(phase === "Receiving objects" ? 250 : 80);
          }
        const folder = (a.folder as string) || (a.url as string).split("/").pop()!.replace(/\.git$/, "");
        const entry = { path: `${(a.parent as string).replace(/[\\/]+$/, "")}/${folder}`, name: folder };
        repoList = [...repoList, entry];
        return { repos: repoList, entry };
      }
      case "cancel_clone":
        mockCancel = true;
        return null;
      case "remote_heads":
        await sleep(400);
        return { default: "main", branches: ["main", "dev", "release/2.0", "gh-pages"] };
      case "clone_folders":
        await sleep(200);
        return {
          rootFiles: 7,
          folders: [
            { name: "docs", files: 412 },
            { name: "packages", files: 18_240 },
            { name: "scripts", files: 36 },
            { name: "src", files: 2_913 },
            { name: "tests", files: 5_102 },
            { name: "third_party", files: 61_877 },
          ],
          chosen: mockClone.folders,
        };
      case "set_clone_folders":
      case "complete_clone":
        console.info(cmd, a);
        mockCancel = false;
        for (let pct = 0; pct <= 100; pct += 10) {
          if (mockCancel) throw "Stopped.";
          await emit("clone-progress", { phase: cmd === "set_clone_folders" ? "Updating files" : "Receiving objects", percent: pct });
          await sleep(150);
        }
        if (cmd === "set_clone_folders") mockClone.folders = (a.folders as string[] | null) ?? null;
        else if (a.action === "history") mockClone.shallowSince = a.more === "all" ? null : "2024-03-02";
        else if (a.action === "files") mockClone.filter = null;
        else if (a.action === "branches") mockClone.singleBranch = null;
        return null;
      case "clone_state":
        return { ...mockClone };
      case "repo_health":
        await sleep(300);
        return mockHealth(maintenanceScheduled, maintained);
      case "run_maintenance":
        await sleep(900);
        maintained = true;
        return {
          before: [{ read: "status", ms: 84 }, { read: "history", ms: 1420 }, { read: "branches", ms: 1810 }],
          after: [{ read: "status", ms: 80 }, { read: "history", ms: 118 }, { read: "branches", ms: 52 }],
        };
      case "schedule_maintenance":
        maintenanceScheduled = a.on as boolean;
        return null;
      case "clone_size":
        await sleep(300);
        return { full: 1_480_000_000, local: 212_000_000 };
      case "publish_info":
        await sleep(300);
        return { kind: a.host === "gitlab.com" ? "gitlab" : "github", owners: [a.login, ...(a.host === "gitlab.com" ? ["demo-club", "demo-club/tools"] : ["demo-org"])], name: "scratch", branch: "main", remote: "origin" };
      case "publish_repo": {
        console.info(cmd, a);
        await sleep(600);
        const p = a.publish as { host: string; owner: string; name: string; private: boolean };
        return {
          message: `Published ${p.owner}/${p.name} as a ${p.private ? "private" : "public"} repository and pushed main.`,
          url: `https://${p.host}/${p.owner}/${p.name}`,
        };
      }
      case "load_graph":
        // Always the whole graph from row 0, under a key that never repeats.
        return { ...mockGraph((a.folded as string[]) ?? [], a.stashes ? stashes : null, (a.worktrees as WorktreeRow[]) ?? [], mockScope((a.hidden as string[]) ?? [], !!a.only)), key: String(Math.random()), from: 0 };
      case "graph_marks": {
        const [first, second, third] = fixture.graph.rows.filter((r) => reachable(r.hash, fixture.branches.headHash as string));
        return {
          unpushed: [first.hash],
          replaced: { [second.hash]: { how: "rewritten", on: "origin/main", by: first.hash }, [third.hash]: { how: "landed", on: "origin/main", by: null } },
        };
      }
      case "list_remotes":
        return remotes;
      case "set_main_remote":
        remotes = remotes.map((r) => ({ ...r, main: r.name === a.name }));
        return `${a.name} is the main remote.`;
      case "remove_remote":
        remotes = remotes.filter((r) => r.name !== a.name);
        return `Removed the remote ${a.name}.`;
      case "search_commits": {
        const q = String(a.query ?? "").trim().toLowerCase();
        if (!q) return [];
        return fixture.graph.rows
          .filter((r) => r.hash.startsWith(q) || r.subject.toLowerCase().includes(q) || r.author.toLowerCase().includes(q))
          .slice(0, Number(a.limit ?? 50))
          .map((r) => ({ hash: r.hash, subject: r.subject, author: r.author, date: r.time }));
      }
      case "graph_search": {
        // Message, author or SHA prefix; `path:` words match the files a commit changed.
        const words = String(a.query ?? "").trim().split(/\s+/).filter(Boolean);
        const paths = words.filter((w) => w.startsWith("path:")).map((w) => w.slice(5)).filter(Boolean);
        const q = words.filter((w) => !w.startsWith("path:")).join(" ").toLowerCase();
        if (!q && !paths.length) return { hashes: [], truncated: false };
        const details = fixture.details as Record<string, { files: { path: string }[] }>;
        const leaves = mockScope((a.hidden as string[]) ?? [], !!a.only);
        const hashes = fixture.graph.rows
          .filter((r) => leaves.commit(r.hash))
          .filter((r) => r.hash !== "worktree")
          .filter((r) => !paths.length || details[r.hash]?.files.some((f) => paths.some((p) => f.path.startsWith(p))))
          .filter((r) => !q || r.hash.startsWith(q) || r.subject.toLowerCase().includes(q) || r.author.toLowerCase().includes(q))
          .map((r) => r.hash);
        return { hashes, truncated: false };
      }
      case "list_files":
        return [...new Set(Object.values(fixture.details).flatMap((d) => d.files.map((f: { path: string }) => f.path)))].sort();
      case "commit_context": {
        const hash = a.hash as string;
        const head = fixture.branches.headHash as string;
        const parents = fixture.graph.rows.find((r) => r.hash === hash)?.parents ?? [];
        const onHead = reachable(hash, head);
        // main is checked out and is the default branch in the demo.
        return { branch: "main", onHead, isHead: hash === head, onDefault: onHead, merge: parents.length > 1, root: !parents.length };
      }
      case "branch_name_problem":
        return nameProblem((a.name as string) ?? "", [], a.except as string | null);
      case "branch_name_problems":
        return (a.names as string[]).map((n, i, all) => nameProblem(n, all.slice(0, i)));
      case "create_branch":
      case "rename_branch":
      case "delete_branch":
      case "move_commit":
      case "reset_to":
      case "checkout_commit":
        console.info(cmd, a);
        op = { ...idle, undo: cmd };
        return `${cmd} (mock)`;
      case "copy_commit":
      case "revert_commit":
        console.info(cmd, a);
        op = { ...idle, undo: cmd };
        return op;
      case "commit_detail": {
        const st = stashes.find((s) => s.hash === a.hash);
        if (st)
          return {
            hash: st.hash,
            parents: [stashBase(st)],
            author: "Demo",
            email: "demo@example.com",
            time: st.time,
            committer: "Demo",
            commitTime: st.time,
            message: st.message,
            files: [
              { status: "M", path: "src/footer.css", oldPath: null, lines: { added: 6, deleted: 2, binary: false } },
              { status: "A", path: "notes/footer-idea.md", oldPath: null, lines: { added: 4, deleted: 0, binary: false } },
            ],
          };
        if (bigDemo && a.hash === fixture.branches.headHash) {
          if (a.download) {
            await sleep(600);
            bigDownloaded = true;
          }
          const lines = bigDownloaded ? { added: 12, deleted: 3, binary: false, capped: false } : null;
          const files = BIG_FILES.map((path) => ({ status: "M", path, oldPath: null, lines }));
          return { ...detailWithLines(a.hash as string), files, missing: bigDownloaded ? 0 : 9874 };
        }
        return { ...(changes.versionDetail(a.hash as string) ?? detailWithLines(a.hash as string)), missing: 0 };
      }
      case "change_of":
        return changes.changeOf(a.hash as string);
      case "change_history":
        return changes.changeHistory(a.hash as string);
      case "version_difference":
        await sleep(200);
        return changes.versionDifference(a.old as string, a.new as string);
      case "version_patch":
        return changes.versionPatch(a.hash as string);
      case "diverged_changes":
        return changes.divergedChanges();
      case "check_restore_version":
        return { branch: "main", later: 2, pushed: (a.files as string[]).length ? 0 : 1, refusal: null };
      case "restore_version":
        console.info(cmd, a);
        op = { ...idle, undo: "Restore a version" };
        return "Restored the version on main. (mock)";
      case "commit_file_diff":
        if (bigDemo) return { path: a.path, section: bigSection(a.lines as number | undefined), text: true, firstParent: null };
        return fakeCommitDiff(a.hash as string, a.path as string);
      case "cleanup_candidates":
        // The first one is merged into its parent branch only.
        return { ...fixture.candidates, candidates: fixture.candidates.candidates.map((c, i) => ({ ...c, mergedParent: i ? null : "epic" })) };
      case "delete_branches":
        return (a.targets as { branch: string; remote: string | null }[]).map((t) => ({
          target: t,
          ok: true,
          message: `Deleted ${t.remote ? `${t.remote}/` : ""}${t.branch} (mock)`,
        }));
      case "restore_branch":
        return `Restored (mock)`;
      case "fetch_all":
        await mockParts([["connect", 600, false], ["receive", 1500, true], ["resolve", 300, true]]);
        return "";
      case "background_fetch":
        return false;
      case "watch_repo":
        watched = a.repo;
        return "everything";
      case "unwatch_repo":
        watched = null;
        return null;
      case "working_status":
        return media ? [...(await mediaFiles()).map(mediaStatus), ...(statusWithLines() as object[])] : statusWithLines();
      case "file_sides": {
        const find = async (which: string) => {
          const res = await fetch(mediaUrl(a.path as string, which));
          return res.ok ? { blob: which === "old" ? "old" : null, size: (await res.arrayBuffer()).byteLength, lfsMissing: false, tooLarge: false } : null;
        };
        return { old: await find("old"), new: await find("new") };
      }
      case "file_bytes":
        return (await fetch(mediaUrl(a.path as string, a.blob ? "old" : "new"))).arrayBuffer();
      case "file_diff": {
        if (media && (await mediaFiles()).includes(a.path as string)) {
          const none = { hunks: [], binary: true, moreLines: 0 };
          return { path: a.path, staged: none, unstaged: none, untracked: false, askFirst: null, lineStaging: false };
        }
        const d = (fixture.diffs as unknown as Record<string, { staged: object; unstaged: object }>)[a.path as string];
        const whole = { ...d, askFirst: null, staged: { ...d.staged, moreLines: 0 }, unstaged: { ...d.unstaged, moreLines: 0 } };
        if (!bigDemo) return whole;
        // New files wait to be asked for; the others are long.
        const none = { hunks: [], binary: false, moreLines: 0 };
        if (a.untracked && !a.big) return { ...whole, staged: none, unstaged: none, askFirst: 12_400_000, lineStaging: false };
        return { ...whole, staged: none, unstaged: bigSection(a.lines as number | undefined), lineStaging: true };
      }
      case "stage_files":
      case "unstage_files":
        console.info(cmd, a);
        for (const p of a.paths as string[]) stagedNow.set(p, cmd === "stage_files" ? "all" : "none");
        return null;
      case "apply_lines":
        console.info(cmd, a);
        return null;
      case "commit":
        return fixture.graph.rows[0].hash;
      case "set_branch_parent": {
        const { branch, parent } = a as { branch: string; parent: string | null };
        if (parent) parents = { ...parents, [branch]: parent };
        else {
          const { [branch]: _gone, ...rest } = parents;
          parents = rest;
        }
        return null;
      }
      case "set_branch_off":
        if (a.on === null) branchOffSet.delete(a.branch as string);
        else branchOffSet.set(a.branch as string, a.on as boolean);
        return null;
      case "branch_name_for":
        return branchName(a.repo as string, a.subject as string);
      case "branch_name_preview":
        return (a.subjects as string[]).map((x) => branchName(repo.path, x, a.pattern as string, a.words as number));
      case "branch_groups":
        await sleep(300);
        return (a.branches as string[]).includes("mixed") ? [["mixed", 2]] : [];
      case "reshape_load": {
        // `?merged`: the branch ends in a merge. A commit that is not on it is behind one too.
        const here = mixedCommits();
        const merged = new URLSearchParams(location.search).has("merged");
        const commits = merged ? [] : [...here];
        // Asked for an earlier commit of the same line.
        while (a.from && commits.length && commits[0].hash !== a.from && byParent(commits[0]).parents.length === 1) commits.unshift(byParent(commits[0]));
        const missing = !!a.from && !commits.some((c) => c.hash === a.from);
        if (missing) commits.splice(0, commits.length, ...(merged ? [] : here));
        for (let n = Number(a.earlier ?? 0); n > 0 && commits.length && byParent(commits[0]).parents.length === 1; n--) commits.unshift(byParent(commits[0]));
        const base = commits.length ? byParent(commits[0]) : fixture.graph.rows.find((r) => r.parents.length > 1)!;
        return {
          branch: "mixed",
          base: base.hash,
          baseSubject: base.subject,
          commits: commits.map((c) => ({ hash: c.hash, subject: c.subject, message: c.subject, author: c.author, time: c.time })),
          pushed: commits.filter((c) => !here.includes(c)).map((c) => c.hash),
          stops: base.parents.length > 1 ? "merge" : base.parents.length ? null : "first",
          missing: missing ? "merge" : null,
          branches: merged || missing ? [{ name: "sliding-underline", merged: missing }, { name: "projects-search", merged: false }] : [],
        };
      }
      case "reshape_apply": {
        console.info(cmd, a);
        const steps = a.steps as { hash: string; action: string }[];
        await mockSteps(steps.map(() => ({ name: "", size: 1 })), false);
        const split = steps.find((s) => s.action === "split");
        const row = split && fixture.graph.rows.find((r) => r.hash === split.hash);
        op = row
          ? { ...idle, kind: "rebase", branch: "mixed", split: { hash: row.hash, subject: row.subject, message: row.subject }, done: 2, total: 3, trackedChanges: 2 }
          : { ...idle, undo: a.label as string, rewrote: `r${Date.now()}` };
        return op;
      }
      case "operation_state":
        return op;
      case "undo_recorded":
        // The conflict is back in the file, and its recording is gone.
        op = { ...op, recorded: op.recorded.filter((r) => r.path !== a.path), conflicted: [...new Set([...op.conflicted, a.path as string])] };
        recordings = recordings.filter((r) => r.path !== a.path);
        return op;
      case "list_recordings":
        return recordings;
      case "forget_recordings":
        recordings = recordings.filter((r) => !(a.ids as string[]).includes(r.id));
        return null;
      case "operation_continue":
      case "operation_abort":
        op = { ...idle, undo: cmd === "operation_continue" ? "Reshape mixed" : null };
        return op;
      case "undo_last":
        op = { ...idle, redo: op.undo };
        return "Undid (mock)";
      case "archive_list": {
        const day = 86_400;
        const now = Math.floor(Date.now() / 1000);
        return [
          { kind: "branch", name: "old-experiment", refName: "refs/git-manager/archive/branch/1/old-experiment", hash: "38eaa05b", subject: "Try a denser footer", time: now - day },
          { kind: "stash", name: "On main: half-done search", refName: "refs/git-manager/archive/stash/1/a1b2c3", hash: "a1b2c3d4", subject: "On main: half-done search", time: now - 3 * day },
          { kind: "remote", name: "origin/snyk-upgrade-0", refName: "refs/git-manager/archive/remote/1/origin/snyk-upgrade-0", hash: "dfb7d73b", subject: "fix: upgrade", time: now - 9 * day },
          { kind: "detached", name: "f40ce1a2", refName: "refs/git-manager/detached/f40ce1a2", hash: "f40ce1a2", subject: "Start prideflag", time: now - 12 * day },
        ];
      }
      case "archive_restore":
      case "archive_forget":
        console.info(cmd, a);
        return cmd === "archive_restore" ? "Restored (mock)." : "Removed it from the archive.";
      case "timeline_list": {
        const now = Math.floor(Date.now() / 1000);
        const head = { branch: fixture.branches.head, hash: fixture.branches.headHash };
        const p = (id: number, ago: number, kind: string, label: string, more = {}) => ({
          id: String(id), time: now - ago, label, kind, head, files: 0, leftOut: [], moved: 0, only: null, next: false, undone: false, ...more,
        });
        return {
          untracked: timelineUntracked,
          points: [
            p(8, 20, "work", "", { files: 3 }),
            p(7, 400, "app", "Undo Move main", { moved: 1, only: "main" }),
            p(6, 900, "app", "Move main", { moved: 1, only: "main", undone: true }),
            p(5, 4000, "app", "Delete branch old-experiment", { moved: 1, only: "old-experiment", next: true }),
            p(4, 9000, "remote", "", { moved: 4 }),
            p(3, 90_000, "outside", "commit: Fix the footer from a terminal", { moved: 1, only: "main" }),
            p(2, 95_000, "work", "", { files: 1 }),
            p(1, 200_000, "start", ""),
          ],
        };
      }
      case "timeline_at": {
        const now = a.id === "8";
        const [first, second] = fixture.graph.rows;
        return {
          id: a.id,
          head: { branch: fixture.branches.head, hash: fixture.branches.headHash },
          graph: { ...mockGraph([], null, [], mockScope([], false)), truncated: true },
          branches: now ? [] : [
            { name: "old-experiment", then: first.hash, now: null, elsewhere: null },
            { name: "main", then: second.hash, now: first.hash, elsewhere: null },
            { name: "feat/made-later", then: null, now: first.hash, elsewhere: null },
            { name: "in-a-worktree", then: second.hash, now: first.hash, elsewhere: "D:/work/other" },
          ],
          tags: now ? 0 : 1,
          files: now || a.id === "2" ? ["src/App.vue", "src/components/footer/Footer.vue", "README.md"] : [],
          leftOut: now ? [] : ["video.mp4"],
          same: now,
        };
      }
      case "timeline_untracked":
        timelineUntracked = a.on as boolean;
        return null;
      case "lost_list": {
        const now = Math.floor(Date.now() / 1000);
        const l = (kind: string, hash: string, subject: string, ago: number, count = 1, replaced = false) => ({
          kind, hash, subject, author: "Someone", time: now - ago, count, replaced,
        });
        const quick = [l("commit", "38eaa05b11", "Try a denser footer", 7000, 3), l("commit", "dfb7d73b22", "Reword me", 50_000, 1, true)];
        if (!a.deep) return quick;
        await new Promise((r) => setTimeout(r, 600));
        return [...quick, l("stash", "a1b2c3d433", "On main: forgotten experiment", 800_000)];
      }
      case "timeline_restore":
      case "timeline_restore_branch":
      case "timeline_restore_work":
      case "lost_restore":
        console.info(cmd, a);
        return "Restored (mock).";
      case "redo_last":
        op = { ...idle, undo: op.redo };
        return "Redid (mock)";
      case "queue_list":
        return queueState();
      case "queue_push":
        queueItems.push(qItem(`q${Date.now()}`, `Push ${a.branch as string} to origin`, a.due as number, "pending"));
        return queueState();
      case "drip_source":
        return {
          branch: a.branch,
          remote: "origin",
          commits: mixedCommits().map((c) => ({ hash: c.hash, subject: c.subject, time: c.time })),
          failing: mixedCommits().filter((c) => (commandChecks[c.hash] as { state?: string })?.state === "failed").map((c) => ({ hash: c.hash, subject: c.subject, time: c.time })),
        };
      case "queue_drip": {
        const dues = a.dues as number[];
        const g = `g${Date.now()}`;
        mixedCommits().forEach((c, i) =>
          queueItems.push(
            qItem(`${g}-${i}`, `Push ${i + 1} of ${dues.length} of ${a.branch as string} to origin: ${c.hash.slice(0, 7)} ${c.subject}`, dues[i], "pending", {
              group: g, step: i + 1, steps: dues.length,
            }),
          ),
        );
        return queueState();
      }
      case "queue_commit": {
        console.info(cmd, a);
        const commits = a.commits as { message: string; lane: number }[];
        const lanes = a.lanes as { branch: string }[];
        const on = [...new Set(commits.map((c) => lanes[c.lane].branch))].sort((x) => (x === "main" ? -1 : 1)).join(", ");
        const more = commits.length > 1 ? ` and ${commits.length - 1} more` : "";
        const drafted = { branch: "main", commits: commits.map((c, i) => ({ hash: `${i}`, lane: c.lane })), lanes };
        const label = `Commit on ${on}: ${commits[0].message.split("\n")[0]}${more}`;
        queueItems.push(qItem(`q${Date.now()}`, label, a.due as number, "pending", { action: { type: "plan", drafted } }));
        return queueState();
      }
      case "queue_cancel": {
        const it = queueItems.find((i) => i.id === a.id);
        queueItems = queueItems.filter(
          (i) => i.id !== a.id && !(a.rest && it?.group && i.group === it.group && (i.step ?? 0) > (it.step ?? 0) && i.state !== "done"),
        );
        return queueState();
      }
      case "queue_run_now": {
        const it = queueItems.find((i) => i.id === a.id);
        if (!it) throw "That item is no longer queued.";
        const ok = it.state !== "failed";
        it.state = ok ? "done" : "failed";
        it.finished = Math.floor(Date.now() / 1000);
        it.message = ok ? "Pushed (mock)." : it.message;
        const out = [{ id: it.id, repo: it.repo, label: it.label, ok, message: it.message ?? "" }];
        void emit("queue-ran", out);
        return out;
      }
      case "queue_clear_finished":
        queueItems = queueItems.filter((i) => i.state !== "done");
        return queueState();
      case "redate_load": {
        const commits = mixedCommits();
        const base = byParent(commits[0]);
        return {
          branch: a.branch,
          base: base.hash,
          baseTime: base.time,
          commits: commits.map((c) => ({ hash: c.hash, subject: c.subject, authorTime: c.time, commitTime: c.time, merge: false })),
          checkedOut: false,
        };
      }
      case "redate_apply": {
        console.info(cmd, a);
        const n = (a.dates as unknown[]).length;
        op = { ...idle, undo: `Spread the dates of ${n} commits on ${a.branch as string}` };
        return `Spread the dates of ${n} commits on ${a.branch as string} (mock).`;
      }
      case "suggest_message":
        if (![...stagedNow.values()].includes("all") && !fixture.status.some((f) => f.staged !== "none"))
          throw "Stage some changes first.";
        return planMessage([...stagedNow.entries()].some(([p, s]) => s === "all" && /helper\.ts$/.test(p)) ? HELPER_UNITS : ["u-readme"]);
      case "commit_plan": {
        if (bigDemo && !a.download) throw "not-downloaded: 37";
        // Footer formatting builds on the unpushed work on main, the search helper on the open
        // child projects-search; removing the readme goes to a branch of its own.
        const o = a.options as { message?: string; noBranching?: boolean; protected?: boolean; startFrom?: string | null; oneCommit?: boolean };
        if (o.oneCommit) {
          // What is staged, as one commit: the readme removal in the demo data.
          const [first, ...more] = (o.message ?? "").split("\n");
          const typed = first.trim();
          const description = more.join("\n").trim();
          const elsewhere = o.protected && !o.noBranching;
          const name = branchName(a.repo as string, typed || "Remove readme.md");
          const lanes = [{ branch: "main", kind: "current", start: null as string | null, parent: null, reason: "" }];
          if (elsewhere) lanes.push({ branch: name, kind: "new", start: o.startFrom ?? "main", parent: null, reason: `main is protected, so it goes on a new branch from ${o.startFrom ?? "main"}.` });
          return {
            staged: true,
            units: splitUnits.filter((u) => u.id === "u-readme"),
            commits: [{ ...planMessage(["u-readme"]), ...(typed && { summary: typed }), ...((typed || description) && { description }), units: ["u-readme"], lane: elsewhere ? 1 : 0 }],
            lanes,
            direct: !elsewhere,
            headTime: Math.floor(Date.now() / 1000) - 3 * 86_400,
          };
        }
        const branching = !o.noBranching && branchOff().includes("main");
        const lanes: { branch: string; kind: string; start: string | null; parent: string | null; reason: string }[] = [
          { branch: "main", kind: "current", start: null, parent: null, reason: "" },
        ];
        if (branching)
          lanes.push(
            { branch: "projects-search", kind: "existing", start: null, parent: null, reason: "It builds on projects-search, an open branch under it (uses search)." },
            { branch: branchName(a.repo as string, "Remove readme.md"), kind: "new", start: "main", parent: "main", reason: "It does not build on the work on main, so it starts a new branch under it." },
          );
        const commits = [
          { ...planMessage(["u-fmt"]), units: ["u-fmt"], lane: 0 },
          { ...planMessage(HELPER_UNITS), units: HELPER_UNITS, lane: branching ? 1 : 0 },
          { ...planMessage(["u-readme"]), units: ["u-readme"], lane: branching ? 2 : 0 },
        ];
        // A protected main takes no commits: the footer work goes to a branch of its own.
        if (o.protected && !o.noBranching) {
          const start = o.startFrom ?? "main";
          lanes.push({ branch: branchName(a.repo as string, "Format footer.css"), kind: "new", start, parent: null, reason: `main is protected, so it goes on a new branch from ${start}.` });
          commits[0].lane = lanes.length - 1;
        }
        const typed = (o.message ?? "").split("\n")[0].trim();
        if (typed) commits[1].summary = typed;
        return { staged: false, units: splitUnits, commits, lanes, direct: false, headTime: Math.floor(Date.now() / 1000) - 3 * 86_400 };
      }
      case "absorb_plan": {
        await sleep(300);
        const allow = a.allow as { pushed: boolean };
        const own = absorbCommits();
        const commits = allow.pushed ? own : own.slice(0, 5);
        // The pushed commit wrote the footer; the others are within reach.
        const to: Record<string, [number, string]> = {
          "u-helper": [2, "search needs it."],
          "u-search-imports": [2, "search needs it."],
          "u-search": [2, "Changes lines it wrote."],
          "u-highlight": [1, "Changes lines next to the ones it wrote."],
          "u-fmt": [5, "Changes lines it wrote."],
        };
        return {
          branch: "main",
          head: own[0].hash,
          commits,
          units: splitUnits.map((u) => ({
            ...u,
            reason: !to[u.id]
              ? "No commit here changed these lines or anything they need."
              : commits[to[u.id][0]] ? to[u.id][1] : `Belongs in "${own[to[u.id][0]].subject}", which is already pushed.`,
          })),
          targets: splitUnits.map((u) => (to[u.id] && commits[to[u.id][0]]?.hash) ?? null),
          stopped: allow.pushed ? null : { why: "pushed", at: own[5] },
        };
      }
      case "absorb_check": {
        await sleep(300);
        const own = absorbCommits();
        const groups = a.groups as { commit: string; units: string[] }[];
        const at = Math.max(...groups.map((g) => own.findIndex((c) => c.hash === g.commit)));
        // The use of the helper does not fit in a commit before the search it changes.
        const early = groups.find((g) => g.units.includes("u-search") && own.findIndex((c) => c.hash === g.commit) > 2);
        const stop = early && own.find((c) => c.hash === early.commit);
        return {
          receipt: {
            branch: "main",
            onto: own[at + 1]?.hash ?? "",
            ontoSubject: own[at + 1]?.subject ?? "",
            kept: 0,
            commits: own.slice(0, at + 1).reverse().map((c) => ({ hash: c.hash, subject: c.subject, fate: "rewritten" })),
            pushed: Math.max(at - 4, 0),
            leftBehind: ["prideflag-copy"],
          },
          conflict: stop ? { hash: stop.hash, subject: stop.subject, files: ["src/search.ts"] } : null,
        };
      }
      case "absorb_apply": {
        console.info(cmd, a);
        const groups = a.groups as { units: string[] }[];
        const n = groups.reduce((sum, g) => sum + g.units.length, 0);
        const what = `${n} ${n === 1 ? "change" : "changes"} into ${groups.length} ${groups.length === 1 ? "commit" : "commits"}`;
        op = { ...idle, undo: `Absorb ${what}`, rewrote: `r${Date.now()}` };
        return `Absorbed ${what} (mock).`;
      }
      case "commit_plan_stage":
        // The first suggested commit: the helper and its use in search.
        for (const f of fixture.status) stagedNow.set(f.path, /helper\.ts$|search\.ts$/.test(f.path) ? "all" : "none");
        return null;
      case "commit_plan_message":
        return planMessage(a.units as string[]);
      case "commit_plan_apply": {
        console.info(cmd, a);
        // `?locked`: a git program that stopped left index.lock behind, until Remove lock file.
        if (new URLSearchParams(location.search).has("locked") && !lockRemoved)
          throw "The commit failed; what was staged is as before. Git cannot change this repository: a git program that stopped left its lock file behind.\nlocked: C:/demo/.git/index.lock";
        const commits = a.commits as { lane: number }[];
        const lanes = a.lanes as { branch: string; kind: string; parent: string | null }[];
        await mockSteps((a.commits as { message: string; units: string[] }[]).map((c) => ({ name: c.message.split("\n")[0], size: c.units.length })));
        const n = commits.length;
        const others = [...new Set(commits.filter((c) => c.lane > 0).map((c) => lanes[c.lane].branch))];
        for (const l of lanes) if (l.kind === "new" && l.parent) parents = { ...parents, [l.branch]: l.parent };
        op = { ...idle, undo: `Commit changes in ${n} parts${others.length ? ` on ${others.join(", ")}` : ""}` };
        const what = `${n} ${n === 1 ? "commit" : "commits"}`;
        if (!others.length) return n === 1 ? "Created 1 commit." : `Created ${what} (mock).`;
        return a.mergeBack
          ? `Created ${what} on ${others.join(", ")}, and merged them into main (mock).`
          : `Created ${what}: the changes on ${others.join(", ")} left the work tree (mock).`;
      }
      case "suggest_branches": {
        const [c1, c2, c3] = a.commits as string[];
        return [
          { name: branchName(a.repo as string, "Add search box using helper"), commits: [c1, c2].filter(Boolean) },
          ...(c3 ? [{ name: branchName(a.repo as string, "Tweak underline"), commits: [c3] }] : []),
        ];
      }
      case "resplit_load": {
        const commits = mixedCommits();
        const base = byParent(commits[0]);
        return {
          branch: a.branch,
          baseRef: (a.base as string | null) ?? "origin/main",
          base: base.hash,
          baseSubject: base.subject,
          commits: commits.map((c) => ({ hash: c.hash, subject: c.subject, message: c.subject, author: c.author, time: c.time })),
          names: commits.map((c) => branchName(a.repo as string, c.subject)),
          checkedOut: a.branch === "main",
        };
      }
      case "resplit_preview": {
        // Pretend the second commit needs the first one: it conflicts unless both share a branch.
        const [c1, c2] = mixedCommits().map((c) => c.hash);
        return (a.groups as { name: string; commits: string[] }[]).map((g, i, all) => {
          const problem = nameProblem(g.name.trim(), all.slice(0, i).map((x) => x.name.trim()));
          const conflict =
            g.commits.includes(c2) && !g.commits.includes(c1)
              ? { hash: c2, subject: "Helper plus footer fix", files: ["src/search.ts"] }
              : null;
          return { name: g.name, problem, conflict };
        });
      }
      case "resplit_create":
        console.info(cmd, a);
        await mockSteps((a.groups as { name: string; commits: string[] }[]).map((g) => ({ name: g.name, size: g.commits.length })));
        op = { ...idle, undo: `Resplit ${a.branch as string} (mock)`, rewrote: `r${Date.now()}` };
        return `Created ${(a.groups as { name: string }[]).map((g) => g.name).join(", ")} (mock).${
          a.moveOff ? ` Moved the commits off ${a.branch as string}.` : a.mergeInto ? ` Merged them into ${a.mergeInto as string}.` : ""
        }`;
      case "merge_preview":
        return {
          source: a.source,
          target: a.target,
          commits: a.source === "mixed" ? 3 : 0,
          alreadyMerged: a.source !== "mixed",
          conflicts: a.target === "main" ? [] : ["src/search.ts"],
          targetCheckedOut: a.target === "main",
          message: `Merge branch '${a.source as string}'${a.target === "main" ? "" : ` into ${a.target as string}`}`,
        };
      case "merge_branch":
        console.info(cmd, a);
        op = { ...idle, undo: `Merge ${a.source as string} into ${a.target as string}` };
        return op;
      case "switch_branch":
        console.info(cmd, a);
        if (dirty)
          throw "error: Your local changes to the following files would be overwritten by checkout:\n\tsrc/search.ts\nPlease commit your changes or stash them before you switch branches.";
        return null;
      case "pull_check":
        return { branch: "main", other: "origin/main", ahead: 1, behind: 2, conflicts: ["src/search.ts"] };
      case "update_check":
        return { branch: "main", other: a.base, ahead: 3, behind: 4, conflicts: [] };
      case "divergence_story": {
        await sleep(300);
        const now = Math.floor(Date.now() / 1000);
        const [x, y, z] = mixedCommits();
        const side = (c: Row, author: string, days: number, same = false) => ({ hash: c.hash, subject: c.subject, author, time: now - days * 86_400, same });
        const theirs = [
          { hash: "b7c1d2e3", subject: "Search: ignore accents", author: "Sam", time: now - 7200, same: false },
          { hash: "c8d2e3f4", subject: z.subject, author: "Sam", time: now - 90_000, same: true },
        ];
        return a.base === "origin/main" ? { ours: [side(x, "Lea", 1)], theirs } : { ours: [side(z, "Lea", 1, true), side(y, "Lea", 2), side(x, "Lea", 3)], theirs };
      }
      case "push_receipt": {
        await sleep(300);
        const list = mixedCommits().map((c) => ({ hash: c.hash, subject: c.subject, author: "Lea" }));
        const main = a.branch === "main";
        return {
          branch: a.branch,
          remote: "origin",
          remoteBranch: a.branch,
          url: "https://github.com/lea/portfolio.git",
          fetchUrl: main ? null : "https://github.com/upstream/portfolio.git",
          login: "lea",
          newBranch: !main,
          commits: main ? list.slice(0, 1) : list,
          total: main ? 1 : 3,
          theirs: a.force ? [{ hash: "b7c1d2e3", subject: "Search: ignore accents", author: "Sam" }] : [],
          theirsTotal: a.force ? 1 : 0,
          lease: main ? "b7c1d2e3f4a5" : null,
          files: main ? [] : [{ path: "public/hero.mp4", size: 18_400_000, binary: true, large: true }, { path: "public/logo.png", size: 8_200, binary: true, large: false }],
          findings: main
            ? []
            : [
                { id: "f1", kind: "GitHub token", path: "scripts/deploy.sh", line: 12, commit: list[1].hash, excerpt: "ghp_a1***" },
                { id: "f2", kind: "password in a URL", path: "tests/fixtures/db.env", line: 3, commit: list[2].hash, excerpt: "postgres://***" },
              ],
          newCommits: main ? 1 : 3,
          scanned: main ? 1 : 3,
        };
      }
      case "secret_lines":
        return a.id === "f1"
          ? {
              above: ["set -euo pipefail", "", "# Uploads the build"],
              before: 'curl --fail -H "Authorization: Bearer ',
              value: "ghp_a1" + "B2c3D4e5F6".repeat(3),
              after: '" "$URL"',
              below: ["", 'echo "done"'],
            }
          : { above: ["# Local only", "PORT=5432"], before: "DATABASE_URL=", value: "postgres://app:" + "hunter22@", after: "db.internal/app", below: ["DEBUG=1"] };
      case "branch_protected":
        await sleep(600);
        return a.branch === "main";
      case "commit_receipt":
        return {
          author: { name: "Lea", email: "lea@home.example", expected: { id: "p1", label: "Work", name: "Lea", email: "lea@work.example", login: "lea", host: "github.com" } },
          lineEndings: [],
          whitespace: ["src/footer.css"],
          large: [{ path: "public/hero.mp4", size: 18_400_000 }],
          generated: ["dist/app.js", "dist/app.js.map"],
          caseOnly: [{ from: "Readme.md", to: "README.md", both: false }],
        };
      case "conflict_radar": {
        await sleep(900);
        const now = Math.floor(Date.now() / 1000);
        return {
          branch: "main",
          compared: 7,
          leftOut: 0,
          overlaps: [
            { branch: "projects-search", remote: false, author: "Lea", time: now - 86_400, shared: 3, conflicts: ["src/search.ts", "src/footer.css"] },
            { branch: "origin/sam/accents", remote: true, author: "Sam", time: now - 4 * 86_400, shared: 1, conflicts: ["src/search.ts"] },
            { branch: "sliding-underline", remote: false, author: "Lea", time: now - 9 * 86_400, shared: 2, conflicts: [] },
          ],
        };
      }
      case "discard_preview": {
        const paths = a.paths as string[];
        const files = statusWithLines().filter((f) => !paths.length || paths.includes(f.path));
        return { tracked: files.filter((f) => !f.untracked), untracked: files.filter((f) => f.untracked), kept: paths.length ? [] : ["vendor/theme/"] };
      }
      case "discard_changes":
        console.info(cmd, a);
        return { hash: "d15ca4d0", name: "stash@{0}", message: "Discarded (mock)", branch: "main", time: Math.floor(Date.now() / 1000) };
      case "rebase_receipt": {
        await sleep(400);
        const commits = mixedCommits();
        return {
          branch: "main",
          onto: commits[0].parents[0],
          ontoSubject: "Tip of the other side",
          kept: 0,
          commits: commits.map((c, i) => ({ hash: c.hash, subject: c.subject, fate: i === 2 ? "present" : "rewritten" })),
          pushed: a.base === "origin/main" ? 0 : 1,
          leftBehind: ["prideflag-copy", "v0.3.0"],
        };
      }
      case "check_rebase": {
        await sleep(1200);
        const c = mixedCommits()[1];
        return a.base === "origin/main" ? { hash: c.hash, subject: c.subject, files: ["src/search.ts"] } : null;
      }
      case "reshape_receipt": {
        const original = mixedCommits();
        const steps = a.steps as { hash: string; action: string; message: string | null }[];
        const at = steps.findIndex((s, i) => s.action !== "pick" || s.message || (original[i] && s.hash !== original[i].hash));
        const kept = at < 0 ? steps.length : steps[at].action === "squash" ? Math.max(at - 1, 0) : at;
        const fates: Record<string, string> = { drop: "dropped", squash: "squashed", split: "split" };
        return {
          branch: "mixed",
          onto: original[0].parents[0],
          ontoSubject: "",
          kept,
          commits: steps.slice(kept).map((s) => ({
            hash: s.hash,
            subject: original.find((c) => c.hash === s.hash)?.subject ?? "",
            fate: fates[s.action] ?? "rewritten",
          })),
          pushed: 0,
          leftBehind: ["prideflag-copy"],
        };
      }
      case "patch_changes": {
        await sleep(300);
        const [one, two, three] = mixedCommits();
        const pair = (c: Row, change: string, diff = "") => ({
          change,
          old: c.hash,
          new: change === "gone" ? null : c.hash.split("").reverse().join(""),
          branch: change === "gone" ? null : "mixed",
          subject: c.subject,
          diff,
        });
        return {
          label: op.undo,
          pairs: [
            pair(one, "same"),
            pair(two, "changed", "@@ src/search.ts: export function search(\n   const words = query.split(\" \");\n-+  return words.length;\n++  return words.filter(Boolean).length;\n  }\n"),
            pair(three, "gone"),
          ],
        };
      }
      case "pull_branch":
        console.info(cmd, a);
        op = { ...idle, undo: cmd };
        return `Pulled 2 commits from origin/${a.branch} into ${a.branch}. (mock)`;
      case "pull":
      case "update_from":
        console.info(cmd, a);
        if (cmd === "pull") await mockParts([["files", 500, false]]);
        else await mockSteps(Array.from({ length: 5 }, () => ({ name: "", size: 1 })), false);
        op = { ...idle, undo: cmd, rewrote: a.mode === "rebase" ? `r${Date.now()}` : null };
        return `${cmd} ${a.mode} (mock)`;
      case "stash_list":
        return stashes;
      case "stash_save": {
        const message = (a.message as string)?.trim() || "WIP on main: 444b330 Add project search";
        stashes = [{ hash: `5a5h${Date.now()}`, name: "stash@{0}", message, branch: "main", time: Math.floor(Date.now() / 1000) }, ...stashes];
        renumber();
        dirty = false;
        return stashes[0];
      }
      case "stash_apply": {
        console.info(cmd, a);
        const st = stashes.find((x) => x.hash === a.hash)!;
        if (a.pop) {
          stashes = stashes.filter((x) => x.hash !== a.hash);
          renumber();
        }
        return a.pop ? `Restored "${st.message}" and removed the stash.` : `Applied "${st.message}"; the stash is kept.`;
      }
      case "stash_drop": {
        const st = stashes.find((x) => x.hash === a.hash)!;
        stashes = stashes.filter((x) => x.hash !== a.hash);
        renumber();
        return st;
      }
      case "stash_restore":
        stashes = [{ hash: a.hash as string, name: "", message: a.message as string, branch: a.branch as string | null, time: Math.floor(Date.now() / 1000) }, ...stashes] as typeof stashes;
        renumber();
        return `Restored the stash "${a.message}".`;
      case "list_profiles":
        return new URLSearchParams(location.search).has("fresh") ? [] : profiles;
      case "save_profile": {
        const p = a.profile as (typeof profiles)[number];
        if (p.id) profiles = profiles.map((x) => (x.id === p.id ? p : x));
        else profiles = [...profiles, { ...p, id: `p${profiles.length + 1}` }];
        return profiles;
      }
      case "delete_profile":
        profiles = profiles.filter((p) => p.id !== a.id);
        return profiles;
      case "repo_identity":
        return identity();
      case "use_profile":
        inUse = a.id as string;
        return identity();
      case "cached_forge_status":
        return null;
      case "forge_status":
        if (a.repo !== repo.path) return { repo: null, login: identity().login.value, prs: [], checks: [], error: null, fetchedAt: null, stale: false };
        // `?signedout`: no stored sign-in, until Sign in is clicked.
        if (new URLSearchParams(location.search).has("signedout") && !signedIn)
          return { repo: null, login: identity().login.value, prs: [], checks: [], error: "not-signed-in: Not signed in to GitHub as demo-user.", fetchedAt: null, stale: false };
        return {
          repo: { kind: gitlab ? "gitlab" : "github", host: forgeHost, owner: "demo-user", name: "demo", remote: "origin", webUrl },
          fetchedAt: Math.floor(Date.now() / 1000),
          stale: false,
          login: identity().login.value,
          defaultBranch: "main",
          prs: [
            {
              number: 12,
              title: "Sliding underline",
              url: "https://github.com/demo-user/demo/pull/12",
              head: "sliding-underline",
              headSha: "79d1fbcd",
              base: "main",
              draft: false,
              author: "demo-user",
              fork: false,
              review: "approved",
            },
            {
              number: 14,
              title: "Keyboard focus ring on the branch picker",
              url: `${webUrl}/pull/14`,
              head: "focus-ring",
              headSha: "c0ffee00",
              base: "main",
              draft: false,
              author: "lea-v",
              fork: true,
              review: "changes",
            },
            {
              number: 15,
              title: "Release notes builder",
              url: `${webUrl}/pull/15`,
              head: "snyk-upgrade-1",
              headSha: "38eaa05b",
              base: "main",
              draft: true,
              author: "demo-user",
              fork: false,
              review: "waiting",
            },
          ],
          pipelines: [
            mockRun(41, "CI", "sliding-underline", "79d1fbcd", "running", 3 * 60, 0),
            mockRun(40, "CI", "main", "b5f8f02c", "success", 2 * 3600, 4 * 60 + 12),
            mockRun(39, "Release", "main", "b5f8f02c", "failure", 2 * 3600 + 30, 58),
            mockRun(38, "CI", "sliding-underline", "79d1fbcd", "canceled", 26 * 3600, 2 * 60),
          ],
          releases: [
            { id: 3, tag: "v0.4.0", name: "v0.4.0", draft: true, prerelease: false, date: new Date(Date.now() - 3600e3).toISOString(), url: `${webUrl}/releases/tag/v0.4.0`, files: attached[3] ?? [], runs: [mockRun(42, "Release", "v0.4.0", "c0ffee01", "running", 3 * 60, 0)] },
            {
              id: 2, tag: "v0.3.0", name: "Sliding underline", draft: false, prerelease: false, date: new Date(Date.now() - 9 * 86400e3).toISOString(), url: `${webUrl}/releases/tag/v0.3.0`,
              runs: [mockRun(33, "Release", "v0.3.0", "b5f8f02c", "success", 9 * 86400, 7 * 60)],
              files: [
                { id: 21, name: "git-manager_0.3.0_x64-setup.exe", size: 6_420_118, downloads: 48, url: `${webUrl}/releases/download/v0.3.0/git-manager_0.3.0_x64-setup.exe` },
                { id: 22, name: "git-manager_0.3.0_aarch64.dmg", size: 9_870_331, downloads: 31, url: `${webUrl}/releases/download/v0.3.0/git-manager_0.3.0_aarch64.dmg` },
                { id: 23, name: "git-manager_0.3.0_amd64.AppImage", size: 88_204_800, downloads: 9, url: `${webUrl}/releases/download/v0.3.0/git-manager_0.3.0_amd64.AppImage` },
                { id: 24, name: "SHA256SUMS", size: 312, downloads: 1, url: `${webUrl}/releases/download/v0.3.0/SHA256SUMS` },
              ],
            },
            { id: 1, tag: "v0.3.0-rc.1", name: "v0.3.0-rc.1", draft: false, prerelease: true, date: new Date(Date.now() - 12 * 86400e3).toISOString(), url: `${webUrl}/releases/tag/v0.3.0-rc.1`, files: [], runs: [] },
          ],
          extrasError: null,
          checks: [
            { branch: "main", sha: "b5f8f02c", checks: checks("success", 3, 0, 0) },
            { branch: "sliding-underline", sha: "79d1fbcd", checks: checks("pending", 2, 0, 1) },
            { branch: "snyk-upgrade-1", sha: "38eaa05b", checks: checks("failure", 1, 2, 0) },
          ],
          error: null,
        };
      case "forge_sign_in_again":
        return null;
      case "push_branch":
        console.info(cmd, a);
        await mockParts([["prepare", 300, true], ["send", 1600, true], ["remote", 700, true]]);
        return `Pushed ${a.branch as string} to origin (mock).`;
      case "pr_draft":
        return {
          title: a.head === "mixed" ? `Mixed: ${mixedCommits()[0].subject}` : (a.head as string),
          body: a.head === "mixed" ? mixedList() : "",
          commits: 3,
          // sliding-underline is on origin but 2 commits behind; the others are not pushed yet.
          unpushed: a.head === "sliding-underline" ? 2 : 3,
          onRemote: a.head === "sliding-underline",
          remote: "origin",
          reviewers: [
            { name: "demo-kim", team: false, files: 4 },
            ...(gitlab ? [] : [{ name: "demo-org/frontend", team: true, files: 3 }]),
            { name: "lea-v", team: false, files: 1 },
          ],
        };
      case "ask_reviewers":
        console.info(cmd, a);
        // `?noreview`: the forge refuses them, after the request was opened.
        if (new URLSearchParams(location.search).has("noreview")) throw "GitHub: Reviews may only be requested from collaborators.";
        return null;
      case "fetch_request_head":
        console.info(cmd, a);
        return "38eaa05b";
      case "check_out_fork_request":
        console.info(cmd, a);
        return `Checked out #${a.number as number} as pr-${a.number as number} (mock).`;
      case "pipeline_choices":
        return {
          workflows: [
            { file: "ci.yml", name: "CI" },
            { file: "release.yml", name: "Release" },
          ],
          branches: ["main", "prideflag-copy", "projects-search", "sliding-underline"],
          ciFile: false,
        };
      case "run_pipeline":
        console.info(cmd, a);
        return `GitHub starts ${String((a as { workflow?: string }).workflow)} on ${String((a as { branch?: string }).branch)} (mock).`;
      case "create_workflow": {
        const slug = String((a as { name?: string }).name ?? "").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "");
        return `.github/workflows/${slug || "ci"}.yml`;
      }
      case "run_pipeline_again":
        console.info(cmd, a);
        return "GitHub runs the failed jobs again (mock).";
      case "release_draft":
        return {
          previous: "v0.3.0",
          notes: "Changes since v0.3.0:\n\n" + mixedList(),
          commits: mixedCommits().length,
          onRemote: false,
          remote: "origin",
          drafts: !gitlab,
        };
      case "create_release": {
        console.info(cmd, a);
        const r = a.release as { tag: string; name: string; publish: boolean; files?: string[]; checksums?: boolean };
        // GitLab sends the files before the release is made; GitHub attaches them afterwards.
        const names = [...(r.files ?? []).map(mockName), ...(r.files?.length && r.checksums ? ["SHA256SUMS"] : [])];
        const files = [];
        for (const [i, name] of names.entries()) {
          const total = name === "SHA256SUMS" ? 312 : mockSize(r.files![i]);
          for (let step = 0; step <= 4; step++) {
            await emit("release-upload", { file: name, index: i, count: names.length, sent: Math.round((total * step) / 4), total });
            await new Promise((done) => setTimeout(done, 250));
          }
          files.push({ id: nextFileId++, name, size: null, downloads: null, url: `${webUrl}/-/releases/${r.tag}/downloads/${name}` });
        }
        return { id: gitlab ? 0 : 9, tag: r.tag, name: r.name || r.tag, draft: !r.publish, prerelease: false, date: new Date().toISOString(), url: `${webUrl}/releases`, files, runs: [] };
      }
      case "release_text":
        await sleep(300);
        return editedText[a.tag as string] ?? { name: a.tag, notes: "Changes since the last one:\n\n" + mixedList(), prerelease: false };
      case "edit_release": {
        console.info(cmd, a);
        const { id, tag, ...text } = a.edit as { id: number; tag: string; name: string; notes: string; prerelease: boolean };
        editedText[tag] = text;
        return { id, tag, name: text.name || tag, draft: tag === "v0.4.0", prerelease: text.prerelease, date: new Date().toISOString(), url: `${webUrl}/releases/tag/${tag}`, files: [], runs: [] };
      }
      case "publish_release":
      case "delete_release_draft":
        console.info(cmd, a);
        return cmd === "publish_release"
          ? { id: a.id, tag: "v0.4.0", name: "v0.4.0", draft: false, prerelease: false, date: new Date().toISOString(), url: `${webUrl}/releases`, files: [], runs: [] }
          : null;
      case "check_release_files": {
        // v0.4.0 is not checked out in the demo, and the .zip is an old build.
        const paths = a.paths as string[];
        return {
          headIsTag: false,
          dirty: true,
          files: paths.map((p) => ({ path: p, name: mockName(p), size: mockSize(p), older: p.endsWith(".zip") })),
        };
      }
      case "attach_release_files": {
        const at = a.attach as { id: number; paths: string[]; replace: boolean; checksums: boolean };
        const names = [...at.paths.map(mockName), ...(at.checksums ? ["SHA256SUMS"] : [])];
        for (const [i, name] of names.entries()) {
          const total = name === "SHA256SUMS" ? 312 : mockSize(at.paths[i]);
          for (let step = 0; step <= 4; step++) {
            await emit("release-upload", { file: name, index: i, count: names.length, sent: Math.round((total * step) / 4), total });
            await new Promise((r) => setTimeout(r, 250));
          }
          const list = (attached[at.id] ??= []).filter((f) => f.name !== name);
          list.push({ id: nextFileId++, name, size: total, downloads: 0, url: `${webUrl}/releases/download/v0.4.0/${name}` });
          attached[at.id] = list;
        }
        return { id: at.id, tag: "v0.4.0", name: "v0.4.0", draft: true, prerelease: false, date: new Date().toISOString(), url: `${webUrl}/releases/tag/v0.4.0`, files: attached[at.id], runs: [] };
      }
      case "delete_release_file":
        attached[a.id as number] = (attached[a.id as number] ?? []).filter((f) => f.id !== a.file);
        return { id: a.id, tag: "v0.4.0", name: "v0.4.0", draft: true, prerelease: false, date: new Date().toISOString(), url: `${webUrl}/releases/tag/v0.4.0`, files: attached[a.id as number], runs: [] };
      case "cancel_release_upload":
        return null;
      case "create_pr":
        console.info(cmd, a);
        return {
          number: 13,
          title: a.title,
          url: "https://github.com/demo-user/demo/pull/13",
          head: a.head,
          headSha: "",
          base: a.base,
          draft: a.draft,
          author: "demo-user",
        };
      case "plugin:webview|set_webview_zoom": {
        // The browser has no webview zoom; CSS zoom looks the same.
        const z = Number((a as { value?: number }).value ?? 1);
        document.documentElement.style.zoom = z === 1 ? "" : String(z);
        return null;
      }
      case "plugin:opener|open_url":
        console.info(cmd, a);
        return null;
      case "get_settings":
        return settings;
      case "save_settings":
        settings = a.settings as typeof settings;
        return settings;
      case "detect_ides":
        return ides;
      case "resolve_ide":
        return resolve(a.repo as string);
      case "test_ide":
      case "open_in_ide":
      case "open_in_terminal":
      case "open_folder":
      case "open_file":
        console.info(cmd, a);
        return cmd === "open_file" ? true : null;
      case "remove_lock":
        await new Promise((r) => setTimeout(r, 400));
        lockRemoved = true;
        return null;
      case "forge_sign_in":
        await new Promise((r) => setTimeout(r, 800));
        signedIn = true;
        return null;
      // `?nogit`: git is missing; `?updates`: newer versions of git and of the app are out.
      case "update_status": {
        const q = new URLSearchParams(location.search);
        const noGit = q.has("nogit");
        const newer = q.has("updates");
        return {
          tools: [
            { id: "git", name: "Git", purpose: "Runs every repository operation", version: noGit ? null : "2.45.1.windows.1", path: noGit ? null : "C:\\Program Files\\Git\\cmd\\git.exe", latest: noGit ? null : "2.56.1.windows.2", outdated: !noGit && newer, desktopCopy: false, canInstall: true, page: "https://git-scm.com/downloads" },
            { id: "gcm", name: "Git Credential Manager", purpose: "Signs in to GitHub and GitLab", version: noGit ? null : "2.6.1", path: null, latest: null, outdated: false, desktopCopy: false, canInstall: true, page: "https://github.com/git-ecosystem/git-credential-manager/releases/latest" },
          ],
          app: { version: "0.0.37", latest: newer ? "0.0.38" : "0.0.37", outdated: newer, url: "https://github.com/pow4you/git-manager/releases/latest", error: null },
        };
      }
      // `?installfail`: installing fails the way winget does when the installer does.
      case "install_tool":
        await new Promise((r) => setTimeout(r, 1500));
        if (new URLSearchParams(location.search).has("installfail")) throw "winget: Installer failed with exit code: 1";
        return "Git is installed.";
      // `?system`: the system asks for shapes, larger text and colours without green.
      case "system_display":
        return new URLSearchParams(location.search).has("system")
          ? { laneShapes: true, textScale: 123, colorVision: "deutan", highContrast: null }
          : { laneShapes: false, textScale: 100, colorVision: null, highContrast: null };
      case "about_info":
        return { version: "0.1.0", gitVersion: "2.45.1.windows.1", configDir: "C:/Users/demo/AppData/Roaming/dev.lea.gitmanager", logDir: "C:/Users/demo/AppData/Roaming/dev.lea.gitmanager/logs" };
      case "log_frontend":
        return null;
      // `?crash`: a crash from the last run is waiting to be reported.
      case "take_crash_reports":
        return new URLSearchParams(location.search).has("crash")
          ? [{ at: "2026-12-17T09:12:44.103Z", version: "0.1.0", os: "windows x86_64", thread: "tokio-runtime-worker", location: "src\\graph.rs:412", message: "index out of bounds: the len is 3 but the index is 3", backtrace: "   0: std::backtrace::Backtrace::force_capture\n   1: git_manager_lib::logging::install_panic_hook::{{closure}}\n   2: git_manager_lib::graph::layout" }]
          : [];
      case "report_context":
        await sleep(150);
        return {
          version: "0.1.0",
          os: "windows x86_64",
          gitVersion: "2.45.1.windows.1",
          log: (a.logLines as number) > 0 ? "2026-12-17T09:12:40.001Z INFO  [main] git_manager_lib: git-manager 0.1.0 started (App, windows x86_64), log level info\n2026-12-17T09:12:41.554Z WARN  [tokio-runtime-worker] git_manager_lib::forge::http: GET /repos/acme/web/pulls answered 502 in 811 ms" : "",
        };
      case "send_feedback":
        await sleep(600);
        return { number: 128, url: "https://github.com/pow4you/git-manager/issues/128" };
      case "git_log":
        return mockGitLog();
      case "open_log_folder":
        console.info(cmd);
        return null;
      case "check_commit_targets": {
        // The demo pretends that main and prideflag-copy conflict, and that moving breaks the next commit.
        const targets = (a.targets as string[]).map((target) => ({
          target,
          files: target === "main" || target === "prideflag-copy" ? ["src/api.ts", "README.md"] : [],
        }));
        const replay = a.moving ? { hash: String(a.hash), subject: "Follow-up that needs it", files: ["src/layout.ts"] } : null;
        return { targets, replay, refusal: null };
      }
      case "check_revert":
        return ["src/App.vue"];
      case "check_reshape": {
        // The demo pretends a new order stops at the first commit that changed place.
        const own = mixedCommits();
        const kept = (a.steps as { hash: string; action: string }[]).filter((s) => s.action !== "drop" && own.some((c) => c.hash === s.hash));
        const original = own
          .map((r) => r.hash)
          .filter((h) => kept.some((k) => k.hash === h));
        const at = kept.find((s, i) => original[i] !== s.hash);
        if (!at) return null;
        const row = fixture.graph.rows.find((r) => r.hash === at.hash);
        return { hash: at.hash, subject: row?.subject ?? "", files: ["src/layout.ts"] };
      }
      case "plugin:dialog|open":
        // Picking files (Attach files) answers two builds; picking a folder answers nothing.
        return (a.options as { multiple?: boolean } | undefined)?.multiple
          ? ["C:\\build\\git-manager_0.4.0_x64-setup.exe", "C:\\build\\git-manager_0.4.0_x64.zip"]
          : null;
      default:
        throw new Error(`mock-ipc: no handler for ${cmd}`);
    }
  };
  mockIPC(
    async (cmd, args) => {
      const a = (args ?? {}) as Args;
      if (cmd === "look_again" || cmd === "settled") {
        if (older && !latest) await new Promise((done) => setTimeout(done, 1000));
        return (latest = await look(a.repo));
      }
      if (strange === "fail" && /^(commit|apply|create|delete|rename|switch|push|pull|sync|stash|discard|stage|reshape_apply|tag|merge|clone|reset|add)/.test(cmd)) throw strangeError();
      const value = strange === null ? await answer(cmd, args) : lacedAnswer(await answer(cmd, plainArgs(args) as Args));
      if (cmd in SAVED) return saved(cmd, a, value);
      tell();
      return value;
    },
    { shouldMockEvents: true },
  );
  // getCurrentWindow() and getCurrentWebview() (zoom, theme) need to know which window this is.
  mockWindows("main");
}
