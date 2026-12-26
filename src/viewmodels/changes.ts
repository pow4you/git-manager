// View-model: changes: the files of the work tree, staging (whole files and lines), the commit
// message being written (one for each stage, see `stageDrafts.ts`) and its suggestions, and committing: one commit, or
// a split into several on their branches. Reads the changes, commitPlan and fileTree stores, asks
// the backend (`@/gateway/changes`) and writes what comes back into them. Views read this, never
// the stores.
//
// Besides the files and the message it has two parts, read as `useChangesVM().plan` and `.tree`,
// so the views that use one part keep their names.
//
// The list of changed files (`git status`) is asked for here (`loadStatus`) and applied by sync's
// reload.
import { defineStore } from "pinia";
import { computed, reactive, watch } from "vue";
import type { AbsorbAllow, AbsorbGroup, CommitPlan, FileStatus, LaneChoice, PlanOptions, ReviewedPlan, Selection, Suggestion } from "@/gateway/changes";
import { changesApi } from "@/gateway/changes";
import type { Since } from "@/gateway/saved";
import { t } from "@/i18n";
import { messageText } from "@/message";
import { newest } from "@/newest";
import { json, readStored, writeStored } from "@/persisted";
import { useChangesStore } from "@/stores/changes";
import { useCommitPlanStore } from "@/stores/commitPlan";
import { useDialogsStore } from "@/stores/dialogs";
import { useFileTreeStore } from "@/stores/fileTree";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { useSettingsStore } from "@/stores/settings";
import { useUiStore } from "@/stores/ui";
import { COMMIT_LINE, withCommitLine } from "@/support";
import { askingToDownload } from "./downloads";
import { useRewriteVM } from "./rewrite";
import { useSyncVM } from "./sync";
import type { CommitCheck } from "@/commitCheck";
import { keysOf, leftToAsk } from "@/commitCheck";
import type { Draft, Drafts } from "./stageDrafts";
import { NO_DRAFT, hasDrafts, readDrafts, splitStage, stageDrafts, stageOf } from "./stageDrafts";
import { useWorkVM } from "./work";

/** JSON; no message at all removes the key. */
const draftCodec = {
  read: (raw: string) => readDrafts(json<Partial<Drafts>>().read(raw)),
  write: (d: Drafts) => (hasDrafts(d) ? JSON.stringify(d) : null),
};

const NO_FOLDERS: ReadonlySet<string> = new Set();

export const useChangesVM = defineStore("changesVM", () => {
  const changes = useChangesStore();
  const repo = useRepoStore();
  const repos = useReposStore();
  const notices = useNoticesStore();

  // ── The message: kept per repository and stage, across restarts ──

  const drafts = stageDrafts();
  const draftKey = () => `draft:${repos.current?.path ?? ""}`;
  const head = () => repo.branchInfo?.headHash ?? null;
  /** The stage on screen: the staged files, or the commit being split. Null before the files are known. */
  const stage = computed(() => {
    if (!repo.branchInfo) return null;
    if (repo.op?.split) return splitStage(repo.op.split.hash);
    return stageOf(repo.files.filter((f) => f.staged !== "none").map((f) => f.path));
  });

  function show(d: Draft) {
    changes.summary = d.summary;
    changes.description = d.description;
    changes.suggestion = d.suggested;
  }

  watch(
    () => repos.current?.path,
    () => {
      drafts.open(readStored(draftKey(), readDrafts(undefined), draftCodec));
      show(NO_DRAFT);
    },
    { immediate: true },
  );
  // Another stage shows its own message. HEAD moved on the same branch while the stage went away:
  // it was committed here, in a terminal or in another app.
  watch(
    () => ({ path: repos.current?.path, stage: stage.value, branch: repo.branchInfo?.head, head: head(), files: repo.files }),
    (now, was) => {
      if (now.stage === null) return;
      const committed = !!was?.head && was.path === now.path && was.branch === now.branch && was.head !== now.head;
      if (now.stage !== drafts.at()) show(drafts.move(now.stage, now.head, committed));
      drafts.prune(now.files.map((f) => f.path), now.head);
      writeStored(draftKey(), drafts.all(), draftCodec);
    },
    { immediate: true },
  );
  watch([() => changes.summary, () => changes.description, () => changes.suggestion], () => {
    if (drafts.at() === null) return;
    drafts.write({ summary: changes.summary, description: changes.description, suggested: changes.suggestion }, head());
    writeStored(draftKey(), drafts.all(), draftCodec);
  });

  const summary = computed({ get: () => changes.summary, set: (v: string) => (changes.summary = v) });
  const description = computed({ get: () => changes.description, set: (v: string) => (changes.description = v) });
  const summaryFree = computed(() => changes.summaryFree);
  const descriptionFree = computed(() => changes.descriptionFree);

  /** After committing or queueing "Commit later": the message went with it. */
  function clearMessage() {
    changes.summary = "";
    changes.description = "";
    changes.suggestion = null;
    changes.noSupport = false;
  }

  /** The line that mentions Git Manager: in new commits only, never in what a rebase or a split
   * makes of commits that exist. */
  const canSupport = computed(() => useSettingsStore().values.supportCommits && !repo.opBlocked && !repo.op?.split);
  const support = reactive({
    line: COMMIT_LINE,
    can: canSupport,
    adding: computed({ get: () => canSupport.value && !changes.noSupport, set: (yes: boolean) => (changes.noSupport = !yes) }),
  });
  /** A commit's message as it is written. */
  const finalMessage = (c: { summary: string; description: string }) => (support.adding ? withCommitLine(messageText(c)) : messageText(c));

  // While splitting a commit, each part starts from the original message.
  watch(
    () => [repo.op?.split?.hash, repo.files.length],
    () => {
      const s = repo.op?.split;
      if (!s || changes.summary || changes.description || !repo.files.length) return;
      const [first, ...rest] = s.message.split("\n");
      changes.summary = first;
      changes.description = rest.join("\n").trim();
    },
    { immediate: true },
  );

  // ── Files: the one shown, and staging ──

  const selectedPath = computed(() => changes.selectedPath);
  const selectedFile = computed(() => changes.selectedFile);
  const busy = computed(() => changes.busy);
  const stagedCount = computed(() => changes.stagedCount);
  const allState = computed(() => changes.allState);
  const pending = computed(() => changes.pending);

  function select(path: string | null) {
    changes.selectedPath = path;
  }

  // Keep the selection while files come and go; fall back to the first file.
  watch(
    () => repo.files,
    (files) => {
      if (!files.some((f) => f.path === changes.selectedPath)) changes.selectedPath = files[0]?.path ?? null;
      changes.pending = new Map();
    },
    { immediate: true },
  );

  /** Runs a change to the work tree. */
  async function run(action: () => Promise<unknown>) {
    changes.busy = true;
    try {
      await action();
      notices.clearError();
    } catch (e) {
      notices.fail(e);
    } finally {
      changes.busy = false;
    }
  }

  /** A renamed file needs its old path in the same call so the rename stays together. */
  const withOldPaths = (files: FileStatus[]) => files.flatMap((f) => (f.oldPath ? [f.path, f.oldPath] : [f.path]));

  /** Stages or unstages files: one file, or everything below a folder of the tree. */
  function toggleFiles(paths: string[], stage: boolean) {
    const current = repos.current;
    if (!current) return;
    const wanted = new Set(paths);
    const next = new Map(changes.pending);
    for (const p of wanted) next.set(p, stage ? "all" : "none");
    changes.pending = next;
    const all = withOldPaths(repo.files.filter((f) => wanted.has(f.path)));
    void run(async () => {
      try {
        await (stage ? changesApi.stageFiles(current.path, all) : changesApi.unstageFiles(current.path, all));
      } catch (e) {
        changes.pending = new Map();
        throw e;
      }
    });
  }

  function toggleAll() {
    const current = repos.current;
    if (!current) return;
    const all = withOldPaths(repo.files);
    void run(() =>
      changes.allState === "all" ? changesApi.unstageFiles(current.path, all) : changesApi.stageFiles(current.path, all),
    );
  }

  /** The uncommitted files (for a reload, which applies them); `since` says which saved answer will do. */
  const loadStatus = (path: string, since?: Since) => changesApi.workingStatus(path, since);

  /** A work tree file's diff, staged and unstaged: the first `lines` lines of each, a large new file only with `big`. */
  const fileDiff = (path: string, file: string, untracked: boolean, lines?: number, big?: boolean) =>
    changesApi.fileDiff(path, file, untracked, lines, big);

  /** What there is of a file before and after a change: of a commit, or of the work tree without one. */
  const fileSides = (path: string, hash: string | null, file: string, oldPath: string | null) => changesApi.fileSides(path, hash, file, oldPath);
  /** One version's contents (`blob` as `fileSides` named it). */
  const fileBytes = async (path: string, file: string, blob: string | null) => new Uint8Array(await changesApi.fileBytes(path, file, blob));

  /** Stages or unstages the selected lines of one file (`section` is where they are now). */
  const applyLines = (path: string, file: string, untracked: boolean, section: "staged" | "unstaged", selections: Selection[]) =>
    changesApi.applyLines(path, file, untracked, section, selections);

  /** Removes a lock file a git program that stopped left behind. */
  const removeLock = (lock: string) => changesApi.removeLock(repos.current?.path ?? "", lock);

  // ── Discarding: shown file by file first ──

  /** Asks before discarding these files; none means every change. */
  const askDiscard = (paths: string[] = []) => void useDialogsStore().open("discard", { paths });
  const discardPreview = (paths: string[]) => changesApi.discardPreview(repos.current?.path ?? "", paths);

  /** The discard dialog's answer. What went can be brought back from the notice or the Archive. */
  function discard(paths: string[]) {
    void useRewriteVM().run(async (r) => {
      const kept = await changesApi.discard(r, paths);
      const message = t("operations.discarded", paths.length);
      notices.say(message, { action: { label: t("operations.bringBack"), run: () => useSyncVM().bringBack(kept) } });
      return message;
    });
  }

  // ── Suggest: fills only fields that are empty or still hold the last suggestion ──

  const suggesting = computed(() => changes.suggesting);

  function fill(s: Suggestion) {
    if (changes.summaryFree) changes.summary = s.summary;
    if (changes.descriptionFree) changes.description = s.description;
    changes.suggestion = s;
  }

  /** A message from the staged changes. */
  async function suggest() {
    const current = repos.current;
    if (!current) return;
    changes.suggesting = true;
    const asked = stage.value;
    try {
      const s = await askingToDownload((download) => changesApi.suggestMessage(current.path, download));
      // Something else is staged by now, or another repository is open.
      if (s && stage.value === asked && repos.current?.path === current.path) fill(s);
    } catch (e) {
      notices.fail(e);
    } finally {
      changes.suggesting = false;
    }
  }

  /** Stages the changes that belong in the next commit, as Suggest split would cut them, in place
   * of what is staged. It writes no message; that is what Suggest is for. */
  function suggestStage() {
    const current = repos.current;
    if (!current) return;
    void run(() => askingToDownload((download) => changesApi.commitPlanStage(current.path, download)));
  }

  // ── Committing: one commit, or a split reviewed in its sheet ──

  const planStore = useCommitPlanStore();
  const ui = useUiStore();
  /** Changes is showing, so the split is worked out in the background. */
  const active = computed(() => ui.view === "changes" && !!repos.current);

  const planOptions = (oneCommit: boolean, noBranching = false): PlanOptions => ({
    message: changes.fullMessage,
    protected: repo.headProtected,
    startFrom: repo.roles?.startFrom ?? null,
    noBranching: noBranching || !!planStore.splitting || !planStore.branch,
    oneCommit,
  });

  /** The plan for a click: asks before downloading what it reads. Null when the answer is no. */
  const planOf = (path: string, options: PlanOptions) =>
    askingToDownload((download) => changesApi.commitPlan(path, options, download));

  // What Suggest split would do with what is staged: asked 500 ms after what it depends on stops
  // changing; only the newest answer is kept. With nothing staged nothing is worked out: the
  // changes are not sorted into commits before someone asks for it.
  const previewToken = newest();
  let previewTimer: ReturnType<typeof setTimeout> | undefined;
  watch(
    () => [active.value, changes.summary, changes.description, changes.stagedCount, repo.files.length, repo.version, repo.headProtected],
    () => {
      clearTimeout(previewTimer);
      const mine = previewToken.begin();
      const path = repos.current?.path;
      if (!active.value || !path) return;
      if (!changes.stagedCount) {
        planStore.splitPreview = null;
        return;
      }
      previewTimer = setTimeout(async () => {
        const p = await changesApi.commitPlan(path, planOptions(false)).catch(() => null);
        if (mine()) planStore.splitPreview = p;
      }, 500);
    },
    { immediate: true },
  );

  /** Authors said to be fine in a repository, kept across restarts: they rarely change. */
  const authorsKey = (path: string) => `authors-ok:${path}`;

  /** What is off about the commit and was not said to be fine; null when nothing is. A part of a
   * split commit is not checked: the commit it comes from exists. */
  async function offAbout(path: string): Promise<CommitCheck | null> {
    if (planStore.splitting) return null;
    const receipt = await changesApi.commitReceipt(path);
    const fine = new Set([...planStore.fine].filter((k) => k.startsWith(path)).map((k) => k.slice(path.length + 1)));
    for (const k of readStored<string[]>(authorsKey(path), [])) fine.add(k);
    return leftToAsk({ receipt, protectedBranch: repo.headProtected ? planStore.branch : null }, fine);
  }

  /** The commit dialog's answer: what it asked about is fine from now on. */
  function commitAnyway(check: CommitCheck, here: boolean) {
    const path = repos.current?.path;
    if (!path) return;
    // Going to a new branch says nothing about committing to the protected one.
    const keys = keysOf(here ? check : { ...check, protectedBranch: null });
    for (const k of keys) planStore.fine.add(`${path} ${k}`);
    const authors = keys.filter((k) => k.startsWith("author:"));
    if (authors.length) writeStored(authorsKey(path), [...new Set([...readStored<string[]>(authorsKey(path), []), ...authors])]);
    return commit(here, true);
  }

  /** A plan of one commit, as it was proposed. */
  function asPlanned(plan: CommitPlan): ReviewedPlan {
    const [c] = plan.commits;
    const lanes = (c.lane === 0 ? [0] : [0, c.lane]).map((i): LaneChoice => {
      const { branch, kind, start, parent } = plan.lanes[i];
      return { branch, kind, start, parent };
    });
    return { commits: [{ message: finalMessage(c), units: c.units, lane: lanes.length - 1 }], lanes, mergeBack: false };
  }

  /** One commit from what is staged: where the plan puts it, or on the checked-out branch with
   * `here`. A commit for another branch switches to it. When something about it is off, a dialog
   * asks first, unless it was `checked`. */
  async function commit(here = false, checked = false) {
    const path = repos.current?.path;
    if (!planStore.canCommit || !path) return;
    changes.busy = true;
    try {
      const check = checked ? null : await offAbout(path);
      if (check) return void useDialogsStore().open("commitCheck", { check });
      const plan = await planOf(path, planOptions(true, here));
      if (!plan) return;
      const done = await useWorkVM().during("commit", () => changesApi.commitPlanApply(path, asPlanned(plan)));
      await useRewriteVM().committed(done);
    } catch (e) {
      notices.fail(e);
    } finally {
      changes.busy = false;
    }
  }

  /** Later: the commit that Commit would make from what is staged, to queue it; null when that failed. */
  async function planToQueue(): Promise<ReviewedPlan | null> {
    const path = repos.current?.path;
    if (!planStore.canCommit || !path) return null;
    changes.busy = true;
    try {
      const plan = await planOf(path, planOptions(true, true));
      return plan && asPlanned(plan);
    } catch (e) {
      notices.fail(e);
      return null;
    } finally {
      changes.busy = false;
    }
  }

  /** Cuts the changes (what is staged, or everything when nothing is) into commits on their
   * branches, and opens the review sheet. */
  async function suggestSplit() {
    const path = repos.current?.path;
    if (!planStore.canSplit || !path) return;
    changes.busy = true;
    try {
      const plan = await planOf(path, planOptions(false));
      if (plan) useDialogsStore().open("review", { plan });
    } catch (e) {
      notices.fail(e);
    } finally {
      changes.busy = false;
    }
  }

  /** Commit later: queues what is staged. The dialog shows the message, so a missing summary is written first. */
  async function later() {
    const queued = await planToQueue();
    if (queued) useDialogsStore().open("schedule", { mode: "commit", branch: repo.branchInfo?.head ?? "", plan: queued });
  }

  const plan = reactive({
    later,
    branch: computed(() => planStore.branch),
    splitting: computed(() => planStore.splitting),
    canCommit: computed(() => planStore.canCommit),
    canSplit: computed(() => planStore.canSplit),
    splitPreview: computed<CommitPlan | null>(() => planStore.splitPreview),
    commit,
    commitAnyway,
    planToQueue,
    suggestSplit,
    /** The review sheet: a message for the commit made of these units. */
    message: (path: string, units: string[]) => changesApi.commitPlanMessage(path, units),
    /** The review sheet: makes the commits on their lanes; returns what happened, for a notice. */
    apply: (path: string, plan: ReviewedPlan) => useWorkVM().during("commit", () => changesApi.commitPlanApply(path, plan)),
    /** The resplit board: commits grouped into branches by what they depend on. Null when that takes a
     * download and the answer is no. */
    suggestBranches: (path: string, commits: string[]) =>
      askingToDownload((download) => changesApi.suggestBranches(path, commits, download)),
  });

  // ── Absorbing what is staged into earlier commits ──

  const absorb = {
    /** Nothing is staged, or an operation or split is in progress. */
    can: computed(() => changes.stagedCount > 0 && !planStore.splitting && !!repo.branchInfo?.head && !repo.opBlocked),
    open: () => void useDialogsStore().open("absorb"),
    /** Null when that takes a download and the answer is no. */
    load: (path: string, allow: AbsorbAllow) => askingToDownload((download) => changesApi.absorbPlan(path, allow, download)),
    check: (path: string, tip: string, groups: AbsorbGroup[], allow: AbsorbAllow) => changesApi.absorbCheck(path, tip, groups, allow),
    apply: (path: string, tip: string, groups: AbsorbGroup[], allow: AbsorbAllow) => changesApi.absorbApply(path, tip, groups, allow),
  };

  // ── File trees: the folders collapsed in each, per view and repository ──

  const treeStore = useFileTreeStore();

  /** Reads a tree's collapsed folders from storage, once. */
  function loadTree(key: string) {
    if (treeStore.collapsed.has(key)) return;
    const saved = readStored<unknown>(`tree:${key}`, []);
    treeStore.collapsed.set(key, new Set(Array.isArray(saved) ? (saved as string[]) : []));
  }

  const collapsedOf = (key: string): ReadonlySet<string> => treeStore.collapsed.get(key) ?? NO_FOLDERS;

  function toggleFolder(key: string, folder: string) {
    const next = new Set(collapsedOf(key));
    if (next.has(folder)) next.delete(folder);
    else next.add(folder);
    treeStore.collapsed.set(key, next);
    writeStored(`tree:${key}`, [...next]);
  }

  const tree = reactive({ load: loadTree, of: collapsedOf, toggle: toggleFolder });

  return {
    summary,
    description,
    summaryFree,
    descriptionFree,
    clearMessage,
    support,
    finalMessage,
    selectedPath,
    selectedFile,
    busy,
    stagedCount,
    allState,
    pending,
    select,
    toggleFiles,
    toggleAll,
    loadStatus,
    fileDiff,
    fileSides,
    fileBytes,
    applyLines,
    removeLock,
    askDiscard,
    discardPreview,
    discard,
    suggesting,
    suggest,
    suggestStage,
    plan,
    absorb: reactive(absorb),
    tree,
  };
});
