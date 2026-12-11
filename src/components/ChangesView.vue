<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { ListChecksIcon, SplitIcon, WandSparklesIcon } from "lucide-vue-next";
import type { CommitPlan, FileStatus, PlanOptions, SplitInfo, Suggestion } from "../api";
import { api, errorText } from "../api";
import DiffView from "./DiffView.vue";
import FileTree from "./FileTree.vue";
import type { TreeFile } from "./FileTree.vue";

const props = defineProps<{
  repo: string;
  files: FileStatus[];
  branch: string | null;
  version: number;
  splitting: SplitInfo | null;
  /** The current branch should not get direct commits (its layout protects it). */
  protectedBranch: boolean;
  /** Where the layout starts new branches. */
  startFrom?: string | null;
}>();
const emit = defineEmits<{
  changed: [];
  /** The plan was written; `message` says what was made. */
  committed: [message: string];
  /** The plan needs a look before it is written. */
  review: [plan: CommitPlan];
  error: [message: string];
  open: [path: string, line?: number];
  commitLater: [message: string];
}>();
const dialogs = useDialogsStore();
const notices = useNoticesStore();
const operations = useOperationsStore();
const repoStore = useRepoStore();

const selectedPath = ref<string | null>(null);
const busy = ref(false);
const summary = ref("");
const description = ref("");
/** The last suggestion, to tell untouched fields from edited ones. */
const suggestion = ref<Suggestion | null>(null);

const selected = computed(() => props.files.find((f) => f.path === selectedPath.value) ?? null);
const stagedCount = computed(() => props.files.filter((f) => f.staged !== "none").length);
const allState = computed(() => {
  if (!props.files.length || stagedCount.value === 0) return "none";
  return props.files.every((f) => f.staged === "all") ? "all" : "partial";
});

// Keep a selection while files come and go; fall back to the first file.
watch(
  () => props.files,
  (files) => {
    if (!files.some((f) => f.path === selectedPath.value)) selectedPath.value = files[0]?.path ?? null;
  },
  { immediate: true },
);

// Commit message drafts survive switching repos and restarting the app. The suggestion is saved
// with them, so it is still known afterwards which fields hold it untouched.
type Draft = { summary?: string; description?: string; suggested?: Suggestion | null };
const draftKey = computed(() => `draft:${props.repo}`);
watch(
  draftKey,
  (key) => {
    const saved = JSON.parse(localStorage.getItem(key) ?? "{}") as Draft;
    summary.value = saved.summary ?? "";
    description.value = saved.description ?? "";
    suggestion.value = saved.suggested ?? null;
  },
  { immediate: true },
);
watch([summary, description, suggestion], () => {
  if (summary.value || description.value) {
    const draft: Draft = { summary: summary.value, description: description.value, suggested: suggestion.value };
    localStorage.setItem(draftKey.value, JSON.stringify(draft));
  } else {
    localStorage.removeItem(draftKey.value);
  }
});

// A suggestion describes what was staged when it was made. Once nothing is staged (committed here,
// from the review sheet, in a terminal or another app, or unstaged), fields that still hold it are cleared, so it
// cannot end up on other changes. Edited fields stay.
watch(
  () => props.version,
  () => {
    const s = suggestion.value;
    if (!s || stagedCount.value > 0) return;
    if (summary.value === s.summary) summary.value = "";
    if (description.value === s.description) description.value = "";
    suggestion.value = null;
  },
);

// While splitting, start each part from the original message.
watch(
  () => [props.splitting?.hash, props.files.length],
  () => {
    const s = props.splitting;
    if (!s || summary.value || description.value || !props.files.length) return;
    const [first, ...rest] = s.message.split("\n");
    summary.value = first;
    description.value = rest.join("\n").trim();
  },
  { immediate: true },
);

const STATUS: Record<string, string> = {
  M: "Modified",
  A: "Added",
  D: "Deleted",
  R: "Renamed",
  C: "Copied",
  T: "Type changed",
  U: "Conflict",
  "?": "New",
};

function letter(f: FileStatus): string {
  if (f.conflicted) return "U";
  if (f.untracked) return "?";
  return f.worktree !== "." ? f.worktree : f.index;
}

async function run(action: () => Promise<unknown>) {
  busy.value = true;
  try {
    await action();
    void repoStore.refresh();
  } catch (e) {
    notices.fail(e);
  } finally {
    busy.value = false;
  }
}

// Staging state shown right after a click, until git's answer reloads the list. Without it
// a folder's checkbox would lag behind the files ticked inside it.
const pending = ref(new Map<string, FileStatus["staged"]>());
watch(
  () => props.files,
  () => (pending.value = new Map()),
);

const treeFiles = computed<TreeFile[]>(() =>
  props.files.map((f) => ({
    path: f.path,
    status: letter(f),
    statusTitle: STATUS[letter(f)] ?? letter(f),
    lines: f.lines,
    title: f.oldPath ? `${f.oldPath} -> ${f.path}` : f.path,
    check: pending.value.get(f.path) ?? f.staged,
  })),
);

/** Stage or unstage files from the tree: one file, or everything below a folder. */
function toggleFiles(items: TreeFile[], stage: boolean) {
  const wanted = new Set(items.map((i) => i.path));
  // A renamed file needs its old path in the same call so the rename stays together.
  const paths = props.files
    .filter((f) => wanted.has(f.path))
    .flatMap((f) => (f.oldPath ? [f.path, f.oldPath] : [f.path]));
  const next = new Map(pending.value);
  for (const p of wanted) next.set(p, stage ? "all" : "none");
  pending.value = next;
  void run(async () => {
    try {
      await (stage ? api.stageFiles(props.repo, paths) : api.unstageFiles(props.repo, paths));
    } catch (e) {
      pending.value = new Map();
      throw e;
    }
  });
}

function toggleAll() {
  const paths = props.files.flatMap((f) => (f.oldPath ? [f.path, f.oldPath] : [f.path]));
  void run(() => (allState.value === "all" ? api.unstageFiles(props.repo, paths) : api.stageFiles(props.repo, paths)));
}

// Suggest fills only fields that are empty or still hold the last suggestion.
const suggesting = ref(false);
const free = (value: string, last: string | undefined) => !value.trim() || value === last;
const summaryFree = computed(() => free(summary.value, suggestion.value?.summary));
const descriptionFree = computed(() => free(description.value, suggestion.value?.description));
const suggestTitle = computed(() => {
  if (stagedCount.value === 0) return "Stage changes to get a suggested message.";
  if (!summaryFree.value && !descriptionFree.value)
    return "Suggest fills only empty fields; clear the summary or the description to get a suggestion.";
  return "Write a message from the staged changes: which functions, components and selectors they add, change or remove";
});

async function suggest() {
  suggesting.value = true;
  try {
    const s = await api.suggestMessage(props.repo);
    if (summaryFree.value) summary.value = s.summary;
    if (descriptionFree.value) description.value = s.description;
    suggestion.value = s;
  } catch (e) {
    notices.fail(e);
  } finally {
    suggesting.value = false;
  }
}

/** Stage the changes that belong in the next commit, as Suggest split would cut them, in place of
 * what is staged, and fill the message fields that are free. */
function suggestStage() {
  void run(async () => {
    const s = await api.commitPlanStage(props.repo);
    if (summaryFree.value) summary.value = s.summary;
    if (descriptionFree.value) description.value = s.description;
    suggestion.value = s;
  });
}

function fullMessage() {
  return description.value.trim() ? `${summary.value.trim()}\n\n${description.value.trim()}` : summary.value.trim();
}

/** Called once a "Commit later" is queued: the message went with it. */
function clearMessage() {
  summary.value = "";
  description.value = "";
  suggestion.value = null;
}
defineExpose({ clearMessage });

// Commit writes what is staged as one commit. Only its branch is picked: the checked-out one,
// or the branch it belongs on (a child it builds on, a new branch off a protected or busy one),
// which the button names. Suggest split cuts the changes into several commits on their branches
// and opens the review sheet.
const canCommit = computed(() => !busy.value && stagedCount.value > 0);
const canSplit = computed(() => !busy.value && props.files.length > 0);
const planOptions = (oneCommit: boolean, noBranching = false): PlanOptions => ({
  message: fullMessage(),
  protected: props.protectedBranch,
  startFrom: props.startFrom ?? null,
  noBranching: noBranching || !!props.splitting || !props.branch,
  oneCommit,
});
const preview = ref<CommitPlan | null>(null);
let previewTimer: ReturnType<typeof setTimeout> | undefined;
let previewToken = 0;
watch(
  () => [summary.value, description.value, stagedCount.value, props.version, props.protectedBranch] as const,
  () => {
    clearTimeout(previewTimer);
    const mine = ++previewToken;
    if (!stagedCount.value) {
      preview.value = null;
      return;
    }
    previewTimer = setTimeout(async () => {
      const p = await api.commitPlan(props.repo, planOptions(true)).catch(() => null);
      if (mine === previewToken) preview.value = p;
    }, 300);
  },
  { immediate: true },
);

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

/** The branch the commit goes to when it is not the checked-out one. */
const elsewhere = computed(() => {
  const p = preview.value;
  return p && !p.direct && p.commits.length === 1 ? p.lanes[p.commits[0].lane] : null;
});

const buttonText = computed(() => {
  const l = elsewhere.value;
  if (l) return l.kind === "new" ? `Commit to new branch ${l.branch}` : `Commit to ${l.branch}`;
  const files = stagedCount.value;
  return `${props.splitting ? "Commit part with" : "Commit"} ${plural(files, "file", "files")}${props.branch ? ` to ${props.branch}` : ""}`;
});

/** One commit from what is staged: where the plan puts it, or on the checked-out branch with
 * `here`. A commit for another branch switches to it. */
async function commit(here = false) {
  if (!canCommit.value) return;
  busy.value = true;
  try {
    const plan = await api.commitPlan(props.repo, planOptions(true, here));
    const c = plan.commits[0];
    const message = summary.value.trim() ? fullMessage() : c.description ? `${c.summary}\n\n${c.description}` : c.summary;
    const choice = (i: number) => {
      const l = plan.lanes[i];
      return { branch: l.branch, kind: l.kind, start: l.start, parent: l.parent };
    };
    const lanes = c.lane === 0 ? [choice(0)] : [choice(0), choice(c.lane)];
    const done = await api.commitPlanApply(props.repo, [{ message, units: c.units, lane: c.lane === 0 ? 0 : 1 }], lanes, false);
    await operations.committed(done);
  } catch (e) {
    notices.fail(e);
  } finally {
    busy.value = false;
  }
}

// The split, worked out in the background so its button can say what it would do.
const splitPreview = ref<CommitPlan | null>(null);
let splitTimer: ReturnType<typeof setTimeout> | undefined;
let splitToken = 0;
watch(
  () => [summary.value, description.value, stagedCount.value, props.files.length, props.version, props.protectedBranch] as const,
  () => {
    clearTimeout(splitTimer);
    const mine = ++splitToken;
    if (!props.files.length) {
      splitPreview.value = null;
      return;
    }
    splitTimer = setTimeout(async () => {
      const p = await api.commitPlan(props.repo, planOptions(false)).catch(() => null);
      if (mine === splitToken) splitPreview.value = p;
    }, 500);
  },
  { immediate: true },
);

const splitText = computed(() => {
  const p = splitPreview.value;
  if (!p) return "Suggest split...";
  if (!p.commits.length) return "Review changes...";
  const lanes = new Set(p.commits.map((c) => c.lane));
  if (p.commits.length === 1 && !lanes.has(0)) {
    const l = p.lanes[p.commits[0].lane];
    return l.kind === "new" ? `Commit to new branch ${l.branch}...` : `Commit to ${l.branch}...`;
  }
  if (lanes.size === 1) return `Commit as ${plural(p.commits.length, "commit", "commits")}...`;
  return `Commit as ${plural(p.commits.length, "commit", "commits")} on ${lanes.size} branches...`;
});

/** Why the split puts commits where it does, each reason once, and what it leaves out. */
const splitTitle = computed(() => {
  const what = `Cut ${stagedCount.value ? "what is staged" : "every change"} into commits that each build on the ones before, put each on the branch it belongs on, and review them before anything is written.`;
  const p = splitPreview.value;
  if (!p) return what;
  const used = new Set(p.commits.map((c) => c.lane));
  const reasons = [...new Set(p.lanes.filter((_, i) => used.has(i) && i > 0).map((l) => `${l.branch}: ${l.reason}`))];
  const placed = new Set(p.commits.flatMap((c) => c.units));
  const left = p.units.filter((u) => !placed.has(u.id)).length;
  if (left) reasons.push(`${plural(left, "change has", "changes have")} no link to the rest and would stay uncommitted.`);
  return [what, ...reasons].join("\n");
});

/** Cut the changes (what is staged, or everything when nothing is) into commits on their
 * branches, and open the review sheet. */
async function suggestSplit() {
  if (!canSplit.value) return;
  busy.value = true;
  try {
    dialogs.open("review", { plan: await api.commitPlan(props.repo, planOptions(false)) });
  } catch (e) {
    notices.fail(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="changes">
    <div class="left">
      <header class="list-head">
        <input
          type="checkbox"
          :checked="allState === 'all'"
          :indeterminate="allState === 'partial'"
          :disabled="busy || !files.length"
          :title="allState === 'all' ? 'Unstage all' : 'Stage all'"
          @change="toggleAll"
        />
        <span>{{ files.length }} changed {{ files.length === 1 ? "file" : "files" }}</span>
        <button
          class="head-btn"
          :disabled="busy || !files.length"
          title="Stage only the changes that belong in the next commit (the first commit Suggest split would make), in place of what is staged, and suggest its message"
          @click="suggestStage"
        >
          <ListChecksIcon :size="14" /> Suggest stage
        </button>
      </header>
      <FileTree
        class="files"
        :files="treeFiles"
        :selected="selectedPath"
        :state-key="`changes:${repo}`"
        checkable
        :busy="busy"
        @select="selectedPath = $event"
        @toggle="toggleFiles"
      />
      <div v-if="!files.length" class="clean muted">No local changes.</div>

      <form class="commit" @submit.prevent="commit()">
        <div class="summary-row">
          <input v-model="summary" class="summary" placeholder="Summary (optional)" :disabled="busy" />
          <button
            type="button"
            class="suggest"
            :disabled="busy || suggesting || stagedCount === 0 || (!summaryFree && !descriptionFree)"
            :title="suggestTitle"
            @click="suggest"
          >
            <WandSparklesIcon :size="14" /> {{ suggesting ? "..." : "Suggest" }}
          </button>
        </div>
        <textarea v-model="description" placeholder="Description" rows="4" :disabled="busy" />
        <div class="commit-row">
          <button
            class="primary"
            :class="{ 'new-branch': elsewhere }"
            type="submit"
            :disabled="!canCommit"
            :title="stagedCount ? 'Commit what is staged as one commit' : 'Stage changes to commit them, or use Suggest split'"
          >
            {{ buttonText }}
          </button>
          <button
            v-if="!splitting"
            type="button"
            :disabled="!canCommit || !branch || !summary.trim()"
            title="Commit what is staged now at a later time"
            @click="dialogs.open('schedule', { mode: 'commit', branch: repoStore.branchInfo?.head ?? '', message: fullMessage() })"
          >
            Later...
          </button>
        </div>
        <p v-if="elsewhere" class="child-reason muted">{{ elsewhere.reason }}</p>
        <div v-if="elsewhere" class="split-row">
          <button
            type="button"
            class="anyway"
            :disabled="!canCommit"
            :title="`Commit what is staged directly to ${branch}`"
            @click="commit(true)"
          >
            Commit to {{ branch }} instead
          </button>
        </div>
        <div class="or" aria-hidden="true">or</div>
        <button type="button" class="split" :disabled="!canSplit" :title="splitTitle" @click="suggestSplit">
          <SplitIcon :size="14" /> {{ splitText }}
        </button>
      </form>
    </div>

    <DiffView
      v-if="selected"
      :repo="repo"
      :file="selected"
      :version="version"
      @changed="repoStore.refresh()"
      @error="notices.fail"
      @open="operations.openInIde"
    />
    <div v-else class="nothing muted">Nothing to commit. Changes made in your IDE show up here.</div>
  </div>
</template>

<style scoped>
.changes {
  display: grid;
  grid-template-columns: minmax(15rem, 30%) minmax(0, 1fr);
  min-height: 0;
  min-width: 0;
}

.left {
  display: flex;
  flex-direction: column;
  min-height: 0;
  border-right: 0.0625rem solid var(--border);
}

.list-head {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.5rem 0.75rem;
  border-bottom: 0.0625rem solid var(--border);
  font-weight: 600;
}

.head-btn {
  display: inline-flex;
  align-items: center;
  gap: 0.25rem;
  margin-left: auto;
  padding: 0.0625rem 0.5rem;
  font-size: 0.75rem;
  font-weight: 400;
  white-space: nowrap;
}

.files {
  flex: 1;
  min-height: 0;
}

.clean {
  flex: 1;
  padding: 1rem 0.75rem;
}

.commit {
  display: flex;
  flex-direction: column;
  gap: 0.375rem;
  padding: 0.625rem 0.75rem;
  border-top: 0.0625rem solid var(--border);
  background: var(--bg-subtle);
}

.commit input,
.commit textarea {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.3125rem 0.5rem;
  resize: vertical;
  user-select: text;
}

.commit .summary {
  flex: 1;
  min-width: 0;
  font-weight: 600;
}

.commit-row {
  display: flex;
  gap: 0.375rem;
}

.commit-row .primary {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* The new branch's name matters more than one line: let it wrap. */
.commit-row .primary.new-branch {
  white-space: normal;
  overflow-wrap: anywhere;
  line-height: 1.3;
}

.child-reason {
  margin: 0;
  font-size: 0.75rem;
}

.split-row {
  display: flex;
  align-items: center;
  gap: 0.375rem;
}

/* "or" between Commit and the split, with a rule on each side. */
.or {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  margin: 0.125rem 0;
  font-size: 0.6875rem;
  color: var(--text-muted);
}

.or::before,
.or::after {
  content: "";
  flex: 1;
  border-top: 0.0625rem solid color-mix(in srgb, var(--text-muted) 55%, transparent);
}

/* A plain button, as wide as the row above it; the name of a new branch may wrap. */
.split {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 0.375rem;
  overflow-wrap: anywhere;
  line-height: 1.3;
}

.anyway {
  padding: 0.125rem 0.5rem;
  font-size: 0.75rem;
  border-color: transparent;
  background: transparent;
  color: var(--text-muted);
}

.anyway:hover:not(:disabled) {
  color: var(--accent);
  background: var(--bg-hover);
}

.summary-row {
  display: flex;
  gap: 0.375rem;
}

.suggest {
  display: inline-flex;
  align-items: center;
  gap: 0.25rem;
  white-space: nowrap;
}

.nothing {
  display: grid;
  place-items: center;
  padding: 1.5rem;
}
</style>
