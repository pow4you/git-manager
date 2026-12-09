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
  border-left: 1px solid var(--border);
}

header {
  padding: 14px 16px 10px;
  border-bottom: 1px solid var(--border);
}

h2 {
  margin: 0 0 6px;
  font-size: 14px;
  font-weight: 600;
}

header p {
  margin: 0 0 10px;
}

.op {
  padding: 6px 8px;
  border-radius: var(--radius);
  background: var(--bg-subtle);
}

.add {
  color: var(--ok);
  font-family: var(--mono);
  font-size: 12px;
}

.del {
  color: var(--danger);
  font-family: var(--mono);
  font-size: 12px;
}

.files-head {
  padding: 8px 16px 4px;
  font-size: 12px;
}

.files {
  flex: 1;
  min-height: 0;
  padding-bottom: 8px;
}
</style>
