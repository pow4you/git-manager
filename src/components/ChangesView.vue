<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { SplitIcon, WandSparklesIcon } from "lucide-vue-next";
import type { CommitTarget, FileStatus, SplitInfo, Suggestion } from "../api";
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
  /** The auto brancher picks the branch each commit belongs on. */
  branchOff?: boolean;
}>();
const emit = defineEmits<{
  changed: [];
  /** `newBranch` when the commit went to another branch than the current one; `picked` when
   * the auto brancher chose it, a new branch or one that was there. */
  committed: [hash: string, newBranch?: string, picked?: "new" | "existing"];
  error: [message: string];
  open: [path: string, line?: number];
  split: [];
  commitLater: [message: string];
}>();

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
// by Split, in a terminal or another app, or unstaged), fields that still hold it are cleared, so it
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
    emit("changed");
  } catch (e) {
    emit("error", errorText(e));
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
    emit("error", errorText(e));
  } finally {
    suggesting.value = false;
  }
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

const canCommit = computed(() => !busy.value && stagedCount.value > 0 && summary.value.trim().length > 0);

// On a protected branch the commit goes to a new branch named from the summary, unless "Commit
// here anyway" is used.
const toNewBranch = computed(() => props.protectedBranch && !props.splitting && !!props.branch);
const newBranchName = ref("");
let nameTimer: ReturnType<typeof setTimeout> | undefined;
let nameToken = 0;
watch(
  () => [toNewBranch.value, summary.value, props.version] as const,
  ([on, text]) => {
    clearTimeout(nameTimer);
    if (!on || !text.trim()) {
      newBranchName.value = "";
      return;
    }
    const mine = ++nameToken;
    nameTimer = setTimeout(async () => {
      const name = await api.branchNameFor(props.repo, text.trim()).catch(() => "");
      if (mine === nameToken) newBranchName.value = name;
    }, 200);
  },
  { immediate: true },
);

// The auto brancher says where the staged changes belong: here (no target), an open child
// branch they build on, or a new branch named from the summary.
const toChild = computed(() => !!props.branchOff && !toNewBranch.value && !props.splitting && !!props.branch);
const childTarget = ref<CommitTarget | null>(null);
let targetTimer: ReturnType<typeof setTimeout> | undefined;
let targetToken = 0;
watch(
  () => [toChild.value, summary.value, stagedCount.value, props.version] as const,
  ([on, text, staged]) => {
    clearTimeout(targetTimer);
    const mine = ++targetToken;
    if (!on || !text.trim() || !staged) {
      childTarget.value = null;
      return;
    }
    targetTimer = setTimeout(async () => {
      const t = await api.commitTarget(props.repo, fullMessage()).catch(() => null);
      if (mine === targetToken) childTarget.value = t;
    }, 300);
  },
  { immediate: true },
);

function submit() {
  if (toNewBranch.value) void commitToNewBranch();
  else if (toChild.value && childTarget.value) void commitToChild();
  else void commit();
}

const childTitle = computed(() => {
  const t = childTarget.value;
  if (!t) return "";
  const where = t.existing
    ? `The commit goes on ${t.branch}, which is checked out afterwards`
    : `Create ${t.branch} from ${t.start}${t.parent ? ` under ${t.parent}` : ""}, switch to it and commit there`;
  return `${t.reason} ${where}; ${props.branch} stays where it is.`;
});

async function commitToChild() {
  const t = childTarget.value;
  if (!canCommit.value || !t) return;
  busy.value = true;
  try {
    const hash = await api.commitToBranch(props.repo, t.branch, fullMessage(), t.existing ? null : t.start, t.parent);
    summary.value = "";
    description.value = "";
    suggestion.value = null;
    childTarget.value = null;
    emit("committed", hash, t.branch, t.existing ? "existing" : "new");
  } catch (e) {
    emit("error", errorText(e));
  } finally {
    busy.value = false;
  }
}

async function commitToNewBranch() {
  if (!canCommit.value || !newBranchName.value) return;
  busy.value = true;
  try {
    const name = newBranchName.value;
    const hash = await api.commitToNewBranch(props.repo, name, fullMessage());
    summary.value = "";
    description.value = "";
    suggestion.value = null;
    emit("committed", hash, name);
  } catch (e) {
    emit("error", errorText(e));
  } finally {
    busy.value = false;
  }
}

async function commit() {
  if (!canCommit.value) return;
  busy.value = true;
  try {
    const message = description.value.trim()
      ? `${summary.value.trim()}\n\n${description.value.trim()}`
      : summary.value.trim();
    const hash = await api.commit(props.repo, message);
    summary.value = "";
    description.value = "";
    suggestion.value = null;
    emit("committed", hash);
  } catch (e) {
    emit("error", errorText(e));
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
          title="Propose how to split the changes into several commits, each with a message"
          @click="emit('split')"
        >
          <SplitIcon :size="14" /> Split into commits...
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

      <form class="commit" @submit.prevent="submit">
        <div class="summary-row">
          <input v-model="summary" class="summary" placeholder="Summary (required)" :disabled="busy" />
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
            v-if="toNewBranch"
            class="primary new-branch"
            type="submit"
            :disabled="!canCommit || !newBranchName"
            :title="`${branch} is protected. Create ${newBranchName || 'a branch named from the summary'} at the current commit, switch to it and commit there; ${branch} stays where it is.`"
          >
            Commit to new branch <span class="mono">{{ newBranchName || "..." }}</span>
          </button>
          <button
            v-else-if="toChild && childTarget"
            class="primary new-branch"
            type="submit"
            :disabled="!canCommit"
            :title="childTitle"
          >
            Commit to {{ childTarget.existing ? "" : "new " }}<span class="mono">{{ childTarget.branch }}</span>
          </button>
          <button v-else class="primary" type="submit" :disabled="!canCommit">
            {{ splitting ? "Commit part with" : "Commit" }} {{ stagedCount }} {{ stagedCount === 1 ? "file" : "files" }}{{
              branch ? ` to ${branch}` : ""
            }}
          </button>
          <button
            v-if="!splitting"
            type="button"
            :disabled="!canCommit || !branch"
            title="Commit what is staged now at a later time"
            @click="emit('commitLater', fullMessage())"
          >
            Later...
          </button>
        </div>
        <p v-if="toChild && childTarget" class="child-reason muted">{{ childTarget.reason }}</p>
        <button
          v-if="toNewBranch || (toChild && childTarget)"
          type="button"
          class="anyway"
          :disabled="!canCommit"
          :title="`Commit ${stagedCount} ${stagedCount === 1 ? 'file' : 'files'} directly to ${branch}`"
          @click="commit"
        >
          Commit to {{ branch }} anyway
        </button>
      </form>
    </div>

    <DiffView
      v-if="selected"
      :repo="repo"
      :file="selected"
      :version="version"
      @changed="emit('changed')"
      @error="emit('error', $event)"
      @open="(path, line) => emit('open', path, line)"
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

.anyway {
  align-self: flex-start;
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

.suggest,
.head-btn {
  display: inline-flex;
  align-items: center;
  gap: 0.25rem;
  white-space: nowrap;
}

.head-btn {
  margin-left: auto;
  padding: 0.0625rem 0.5rem;
  font-size: 0.75rem;
  font-weight: 400;
}

.nothing {
  display: grid;
  place-items: center;
  padding: 1.5rem;
}
</style>
