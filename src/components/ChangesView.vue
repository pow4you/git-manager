<script setup lang="ts">
import { computed, ref, watch } from "vue";
import type { FileStatus, SplitInfo } from "../api";
import { api, errorText } from "../api";
import DiffView from "./DiffView.vue";

const props = defineProps<{
  repo: string;
  files: FileStatus[];
  branch: string | null;
  version: number;
  splitting: SplitInfo | null;
}>();
const emit = defineEmits<{ changed: []; committed: [hash: string]; error: [message: string]; open: [path: string, line?: number] }>();

const selectedPath = ref<string | null>(null);
const busy = ref(false);
const summary = ref("");
const description = ref("");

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

// Commit message drafts survive switching repos and restarting the app.
const draftKey = computed(() => `draft:${props.repo}`);
watch(
  draftKey,
  (key) => {
    const saved = JSON.parse(localStorage.getItem(key) ?? "{}") as { summary?: string; description?: string };
    summary.value = saved.summary ?? "";
    description.value = saved.description ?? "";
  },
  { immediate: true },
);
watch([summary, description], () => {
  if (summary.value || description.value) {
    localStorage.setItem(draftKey.value, JSON.stringify({ summary: summary.value, description: description.value }));
  } else {
    localStorage.removeItem(draftKey.value);
  }
});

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

function toggleFile(f: FileStatus) {
  // A renamed file needs its old path in the same call so the rename stays together.
  const paths = f.oldPath ? [f.path, f.oldPath] : [f.path];
  void run(() => (f.staged === "all" ? api.unstageFiles(props.repo, paths) : api.stageFiles(props.repo, paths)));
}

function toggleAll() {
  const paths = props.files.flatMap((f) => (f.oldPath ? [f.path, f.oldPath] : [f.path]));
  void run(() => (allState.value === "all" ? api.unstageFiles(props.repo, paths) : api.stageFiles(props.repo, paths)));
}

const canCommit = computed(() => !busy.value && stagedCount.value > 0 && summary.value.trim().length > 0);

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
      </header>
      <ul class="files">
        <li
          v-for="f in files"
          :key="f.path"
          :class="{ active: f.path === selectedPath }"
          :title="f.oldPath ? `${f.oldPath} -> ${f.path}` : f.path"
          @click="selectedPath = f.path"
        >
          <input
            type="checkbox"
            :checked="f.staged === 'all'"
            :indeterminate="f.staged === 'partial'"
            :disabled="busy"
            @click.stop
            @change="toggleFile(f)"
          />
          <span class="path">{{ f.path }}</span>
          <span class="status" :class="'s-' + letter(f)" :title="STATUS[letter(f)] ?? letter(f)">{{ letter(f) }}</span>
        </li>
      </ul>
      <div v-if="!files.length" class="clean muted">No local changes.</div>

      <form class="commit" @submit.prevent="commit">
        <input v-model="summary" class="summary" placeholder="Summary (required)" :disabled="busy" />
        <textarea v-model="description" placeholder="Description" rows="4" :disabled="busy" />
        <button class="primary" type="submit" :disabled="!canCommit">
          {{ splitting ? "Commit part with" : "Commit" }} {{ stagedCount }} {{ stagedCount === 1 ? "file" : "files" }}{{
            branch ? ` to ${branch}` : ""
          }}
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
  grid-template-columns: minmax(240px, 30%) minmax(0, 1fr);
  min-height: 0;
  min-width: 0;
}

.left {
  display: flex;
  flex-direction: column;
  min-height: 0;
  border-right: 1px solid var(--border);
}

.list-head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 12px;
  border-bottom: 1px solid var(--border);
  font-weight: 600;
}

.files {
  flex: 1;
  overflow: auto;
  list-style: none;
  margin: 0;
  padding: 0;
}

.files li {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 3px 12px;
  cursor: default;
}

.files li:hover {
  background: var(--bg-hover);
}

.files li.active {
  background: var(--bg-selected);
  box-shadow: var(--selected-mark);
}

.path {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  direction: rtl;
  text-align: left;
}

.status {
  flex: none;
  width: 14px;
  font-family: var(--mono);
  font-size: 11px;
  font-weight: 600;
  text-align: center;
}

.s-A,
.s-\? {
  color: var(--ok);
}

.s-D,
.s-U {
  color: var(--danger);
}

.s-M,
.s-T {
  color: var(--lane-6);
}

.s-R,
.s-C {
  color: var(--lane-1);
}

.clean {
  flex: 1;
  padding: 16px 12px;
}

.commit {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 10px 12px;
  border-top: 1px solid var(--border);
  background: var(--bg-subtle);
}

.commit input,
.commit textarea {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 5px 8px;
  resize: vertical;
  user-select: text;
}

.commit .summary {
  font-weight: 600;
}

.nothing {
  display: grid;
  place-items: center;
  padding: 24px;
}
</style>
