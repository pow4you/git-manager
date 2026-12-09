<script setup lang="ts">
import { computed } from "vue";
import type { CommitDetail, FileChange } from "../api";
import { formatDate } from "../api";
import FileTree from "./FileTree.vue";
import type { TreeFile } from "./FileTree.vue";

const props = defineProps<{
  repo: string;
  detail: CommitDetail | null;
  loading: boolean;
  canReshape: boolean;
  /** Path of the file shown in the preview below the graph. */
  previewPath: string | null;
}>();
const emit = defineEmits<{
  open: [file: string];
  select: [hash: string];
  reshape: [hash: string];
  preview: [file: FileChange];
}>();

const subject = computed(() => props.detail?.message.split("\n")[0] ?? "");
const body = computed(() => props.detail?.message.split("\n").slice(1).join("\n").trim() ?? "");

const STATUS: Record<string, string> = {
  A: "Added",
  M: "Modified",
  D: "Deleted",
  R: "Renamed",
  C: "Copied",
  T: "Type changed",
};

const treeFiles = computed<TreeFile[]>(() =>
  (props.detail?.files ?? []).map((f) => ({
    path: f.path,
    status: f.status,
    statusTitle: STATUS[f.status] ?? f.status,
    lines: f.lines,
    title: f.oldPath ? `${f.oldPath} -> ${f.path}` : f.path,
    noOpen: f.status === "D",
  })),
);

function preview(path: string) {
  const f = props.detail?.files.find((x) => x.path === path);
  if (f) emit("preview", f);
}

function copy(text: string) {
  void navigator.clipboard?.writeText(text);
}
</script>

<template>
  <section class="detail">
    <div v-if="!detail" class="empty muted">{{ loading ? "Loading..." : "Select a commit." }}</div>
    <template v-else>
      <header>
        <h2>{{ subject }}</h2>
        <pre v-if="body" class="body">{{ body }}</pre>
        <dl>
          <dt>Author</dt>
          <dd :title="detail.email">{{ detail.author }}</dd>
          <dt>Date</dt>
          <dd>{{ formatDate(detail.time) }}</dd>
          <template v-if="detail.committer !== detail.author">
            <dt>Committer</dt>
            <dd>{{ detail.committer }}</dd>
          </template>
          <dt>Commit</dt>
          <dd>
            <button class="link mono" title="Copy full hash" @click="copy(detail.hash)">
              {{ detail.hash.slice(0, 10) }}
            </button>
          </dd>
          <dt>{{ detail.parents.length > 1 ? "Parents" : "Parent" }}</dt>
          <dd>
            <span v-if="detail.parents.length === 0" class="muted">none (first commit)</span>
            <button
              v-for="p in detail.parents"
              :key="p"
              class="link mono parent"
              title="Go to parent"
              @click="emit('select', p)"
            >
              {{ p.slice(0, 10) }}
            </button>
          </dd>
        </dl>
        <div class="actions">
          <button
            :disabled="!canReshape || detail.parents.length === 0"
            title="Reorder, reword, squash, split or drop this commit and the ones after it on the current branch"
            @click="emit('reshape', detail.hash)"
          >
            Reshape from here...
          </button>
        </div>
      </header>
      <div class="files-head muted">
        <span>{{ detail.files.length }} {{ detail.files.length === 1 ? "file" : "files" }}</span>
        <span v-if="detail.parents.length > 1">(compared with the first parent)</span>
        <span class="hint">Click a file to preview it</span>
      </div>
      <FileTree
        class="files"
        :files="treeFiles"
        :selected="previewPath"
        :state-key="`commit:${repo}`"
        openable
        @select="preview"
        @open="emit('open', $event)"
      />
    </template>
  </section>
</template>

<style scoped>
.detail {
  display: flex;
  flex-direction: column;
  min-height: 0;
  border-left: 0.0625rem solid var(--border);
  user-select: text;
}

.empty {
  padding: 1.5rem 1rem;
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

.body {
  margin: 0 0 0.625rem;
  font: inherit;
  white-space: pre-wrap;
  color: var(--text-muted);
  max-height: 10rem;
  overflow: auto;
}

dl {
  display: grid;
  grid-template-columns: auto 1fr;
  gap: 0.125rem 0.75rem;
  margin: 0;
}

dt {
  color: var(--text-muted);
}

dd {
  margin: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}

.actions {
  margin-top: 0.625rem;
}

.parent + .parent {
  margin-left: 0.5rem;
}

.files-head {
  display: flex;
  flex-wrap: wrap;
  gap: 0.125rem 0.375rem;
  padding: 0.5rem 1rem 0.25rem;
  font-size: 0.75rem;
}

.files-head > * {
  white-space: nowrap;
}

.files-head .hint {
  margin-left: auto;
}

.files {
  flex: 1;
  min-height: 0;
  padding-bottom: 0.5rem;
  user-select: none;
}
</style>
