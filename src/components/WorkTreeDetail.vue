<script setup lang="ts">
// The right-hand panel when the graph's "Uncommitted changes" row is selected: the work tree's
// files as a tree (click one to preview it below the graph) and a way into Changes.
import { computed } from "vue";
import type { FileStatus, OperationState } from "../api";
import FileTree from "./FileTree.vue";
import type { TreeFile } from "./FileTree.vue";

const props = defineProps<{
  repo: string;
  files: FileStatus[];
  op: OperationState | null;
  /** Message for a rebase, merge or other operation in progress. */
  opMessage: string;
  previewPath: string | null;
}>();
const emit = defineEmits<{ preview: [file: FileStatus]; open: [path: string]; changes: [] }>();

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

const treeFiles = computed<TreeFile[]>(() =>
  props.files.map((f) => ({
    path: f.path,
    status: letter(f),
    statusTitle: STATUS[letter(f)] ?? letter(f),
    lines: f.lines,
    title: f.oldPath ? `${f.oldPath} -> ${f.path}` : f.path,
    noOpen: f.worktree === "D",
  })),
);

const totals = computed(() => {
  let added = 0;
  let deleted = 0;
  for (const f of props.files) {
    if (!f.lines || f.lines.binary) continue;
    added += f.lines.added;
    deleted += f.lines.deleted;
  }
  return { added, deleted };
});
const staged = computed(() => props.files.filter((f) => f.staged !== "none").length);

function preview(path: string) {
  const f = props.files.find((x) => x.path === path);
  if (f) emit("preview", f);
}
</script>

<template>
  <aside class="detail">
    <header>
      <h2>Uncommitted changes</h2>
      <p v-if="opMessage" class="op">{{ opMessage }}</p>
      <p class="muted">
        {{ files.length }} {{ files.length === 1 ? "file" : "files" }}
        <span class="add">+{{ totals.added }}</span> <span class="del">-{{ totals.deleted }}</span
        ><template v-if="staged">, {{ staged }} staged</template>
      </p>
      <button class="primary" @click="emit('changes')">Open Changes</button>
    </header>
    <div class="files-head muted">
      <span>Click a file to preview it</span>
    </div>
    <FileTree
      class="files"
      :files="treeFiles"
      :selected="previewPath"
      :state-key="`worktree:${repo}`"
      openable
      @select="preview"
      @open="emit('open', $event)"
    />
  </aside>
</template>

<style scoped>
.detail {
  display: flex;
  flex-direction: column;
  min-height: 0;
  min-width: 0;
  border-left: 0.0625rem solid var(--border);
}

header {
  padding: 0.875rem 1rem 0.625rem;
  border-bottom: 0.0625rem solid var(--border);
}

h2 {
  margin: 0 0 0.375rem;
  font-size: 0.875rem;
  font-weight: 600;
}

header p {
  margin: 0 0 0.625rem;
}

.op {
  padding: 0.375rem 0.5rem;
  border-radius: var(--radius);
  background: var(--bg-subtle);
}

.add {
  color: var(--ok);
  font-family: var(--mono);
  font-size: 0.75rem;
}

.del {
  color: var(--danger);
  font-family: var(--mono);
  font-size: 0.75rem;
}

.files-head {
  padding: 0.5rem 1rem 0.25rem;
  font-size: 0.75rem;
}

.files {
  flex: 1;
  min-height: 0;
  padding-bottom: 0.5rem;
}
</style>
