// View-model: changes: the files of the work tree, staging (whole files and lines), the commit
// message being written (kept per repository) and its suggestions, and committing: one commit, or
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
import type { CommitPlan, FileStatus, LaneChoice, PlanOptions, PlannedCommit, Selection, Suggestion } from "@/gateway/changes";
import { changesApi } from "@/gateway/changes";
import { newest } from "@/newest";
import { json, readStored, writeStored } from "@/persisted";
import { useChangesStore } from "@/stores/changes";
import { useCommitPlanStore } from "@/stores/commitPlan";
import { useDialogsStore } from "@/stores/dialogs";
import { useFileTreeStore } from "@/stores/fileTree";
import { useNoticesStore } from "@/stores/notices";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { useUiStore } from "@/stores/ui";
import { useSyncVM } from "./sync";

type Draft = { summary?: string; description?: string; suggested?: Suggestion | null };

/** JSON; an empty draft removes the key. */
const draftCodec = {
  read: json<Draft>().read,
  write: (d: Draft) => (d.summary || d.description ? JSON.stringify(d) : null),
};

const NO_FOLDERS: ReadonlySet<string> = new Set();

export const useChangesVM = defineStore("changesVM", () => {
  const changes = useChangesStore();
  const repo = useRepoStore();
  const repos = useReposStore();
  const notices = useNoticesStore();

  // ── The message: kept per repository, across restarts ──

  // The suggestion is saved with the draft, so it is still known afterwards which fields hold it
  // untouched.
  const draftKey = () => `draft:${repos.current?.path ?? ""}`;
  watch(
    () => repos.current?.path,
    () => {
      const saved = readStored<Draft>(draftKey(), {}, draftCodec);
      changes.summary = saved.summary ?? "";
      changes.description = saved.description ?? "";
      changes.suggestion = saved.suggested ?? null;
    },
    { immediate: true },
  );
  watch([() => changes.summary, () => changes.description, () => changes.suggestion], () => {
    const draft: Draft = { summary: changes.summary, description: changes.description, suggested: changes.suggestion };
    writeStored(draftKey(), draft, draftCodec);
  });

  const summary = computed({ get: () => changes.summary, set: (v: string) => (changes.summary = v) });
  const description = computed({ get: () => changes.description, set: (v: string) => (changes.description = v) });
  const summaryFree = computed(() => changes.summaryFree);
  const descriptionFree = computed(() => changes.descriptionFree);

  /** The message as git takes it: summary, blank line, description. */
  const fullMessage = () => changes.fullMessage;

  /** After committing or queueing "Commit later": the message went with it. */
  function clearMessage() {
    changes.summary = "";
    changes.description = "";
    changes.suggestion = null;
  }

  // A suggestion describes what was staged when it was made. Once nothing is staged (committed
  // here, from the review sheet, in a terminal or another app, or unstaged), fields that still hold
  // it are cleared, so it cannot end up on other changes. Edited fields stay.
  watch(
    () => repo.version,
    () => {
      const s = changes.suggestion;
      if (!s || changes.stagedCount > 0) return;
      if (changes.summary === s.summary) changes.summary = "";
      if (changes.description === s.description) changes.description = "";
      changes.suggestion = null;
    },
  );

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

  /** Runs a change to the work tree, then reloads. */
  async function run(action: () => Promise<unknown>) {
    changes.busy = true;
    try {
      await action();
      void useSyncVM().refresh();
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

  /** The uncommitted files, as git says them now (for a reload, which applies them). */
  const loadStatus = (path: string) => changesApi.workingStatus(path);

  /** A work tree file's diff, staged and unstaged. */
  const fileDiff = (path: string, file: string, untracked: boolean) => changesApi.fileDiff(path, file, untracked);

  /** Stages or unstages the selected lines of one file (`section` is where they are now). */
  const applyLines = (path: string, file: string, untracked: boolean, section: "staged" | "unstaged", selections: Selection[]) =>
    changesApi.applyLines(path, file, untracked, section, selections);

  /** Removes a lock file a git program that stopped left behind. */
  const removeLock = (lock: string) => changesApi.removeLock(repos.current?.path ?? "", lock);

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
    try {
      fill(await changesApi.suggestMessage(current.path));
    } catch (e) {
      notices.fail(e);
    } finally {
      changes.suggesting = false;
    }
  }

  /** Stages the changes that belong in the next commit, as Suggest split would cut them, in place
   * of what is staged, and fills the message fields that are free. */
  function suggestStage() {
    const current = repos.current;
    if (!current) return;
    void run(async () => fill(await changesApi.commitPlanStage(current.path)));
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

  // What Suggest split would do: asked 500 ms after what it depends on stops changing; only the
  // newest answer is kept.
  const previewToken = newest();
  let previewTimer: ReturnType<typeof setTimeout> | undefined;
  watch(
    () => [active.value, changes.summary, changes.description, changes.stagedCount, repo.files.length, repo.version, repo.headProtected],
    () => {
      clearTimeout(previewTimer);
      const mine = previewToken.begin();
      const path = repos.current?.path;
      if (!active.value || !path) return;
      if (!repo.files.length) {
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

  /** One commit from what is staged: where the plan puts it, or on the checked-out branch with
   * `here`. A commit for another branch switches to it. */
  async function commit(here = false) {
    const path = repos.current?.path;
    if (!planStore.canCommit || !path) return;
    changes.busy = true;
    try {
      const plan = await changesApi.commitPlan(path, planOptions(true, here));
      const c = plan.commits[0];
      const message = changes.summary.trim() ? changes.fullMessage : c.description ? `${c.summary}\n\n${c.description}` : c.summary;
      const choice = (i: number) => {
        const l = plan.lanes[i];
        return { branch: l.branch, kind: l.kind, start: l.start, parent: l.parent };
      };
      const lanes = c.lane === 0 ? [choice(0)] : [choice(0), choice(c.lane)];
      const done = await changesApi.commitPlanApply(path, [{ message, units: c.units, lane: c.lane === 0 ? 0 : 1 }], lanes, false);
      // Until rewrite has its view-model, what follows a commit goes through the operations store.
      await useOperationsStore().committed(done);
    } catch (e) {
      notices.fail(e);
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
      useDialogsStore().open("review", { plan: await changesApi.commitPlan(path, planOptions(false)) });
    } catch (e) {
      notices.fail(e);
    } finally {
      changes.busy = false;
    }
  }

  const plan = reactive({
    branch: computed(() => planStore.branch),
    splitting: computed(() => planStore.splitting),
    canCommit: computed(() => planStore.canCommit),
    canSplit: computed(() => planStore.canSplit),
    splitPreview: computed<CommitPlan | null>(() => planStore.splitPreview),
    commit,
    suggestSplit,
    /** The review sheet: a message for the commit made of these units. */
    message: (path: string, units: string[]) => changesApi.commitPlanMessage(path, units),
    /** The review sheet: makes the commits on their lanes; returns what happened, for a notice. */
    apply: (path: string, commits: PlannedCommit[], lanes: LaneChoice[], mergeBack: boolean) =>
      changesApi.commitPlanApply(path, commits, lanes, mergeBack),
    /** The resplit board: commits grouped into branches by what they depend on. */
    suggestBranches: (path: string, commits: string[]) => changesApi.suggestBranches(path, commits),
  });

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
    fullMessage,
    clearMessage,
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
    applyLines,
    removeLock,
    suggesting,
    suggest,
    suggestStage,
    plan,
    tree,
  };
});
