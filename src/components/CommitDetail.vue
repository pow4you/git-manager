<script setup lang="ts">
import { computed } from "vue";
import type { CommitDetail } from "../api";
import { formatDate } from "../api";
import { ideName } from "../ide";

const props = defineProps<{ detail: CommitDetail | null; loading: boolean; canReshape: boolean }>();
const emit = defineEmits<{ open: [file: string]; select: [hash: string]; reshape: [hash: string] }>();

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
        {{ detail.files.length }} {{ detail.files.length === 1 ? "file" : "files" }}
        <span v-if="detail.parents.length > 1">(compared with first parent)</span>
      </div>
      <ul class="files">
        <li v-for="f in detail.files" :key="f.path" :title="f.oldPath ? `${f.oldPath} -> ${f.path}` : f.path">
          <span class="status" :class="'s-' + f.status" :title="STATUS[f.status] ?? f.status">{{ f.status }}</span>
          <span class="path">{{ f.path }}</span>
          <button
            class="open"
            :disabled="f.status === 'D'"
            :title="f.status === 'D' ? 'File was deleted in this commit' : `Open the current version in ${ideName}`"
            @click="emit('open', f.path)"
          >
            {{ ideName }}
          </button>
        </li>
      </ul>
    </template>
  </section>
</template>

<style scoped>
.detail {
  display: flex;
  flex-direction: column;
  min-height: 0;
  border-left: 1px solid var(--border);
  user-select: text;
}

.empty {
  padding: 24px 16px;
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

.body {
  margin: 0 0 10px;
  font: inherit;
  white-space: pre-wrap;
  color: var(--text-muted);
  max-height: 160px;
  overflow: auto;
}

dl {
  display: grid;
  grid-template-columns: auto 1fr;
  gap: 2px 12px;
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
  margin-top: 10px;
}

.parent + .parent {
  margin-left: 8px;
}

.files-head {
  padding: 8px 16px 4px;
  font-size: 12px;
}

.files {
  flex: 1;
  overflow: auto;
  list-style: none;
  margin: 0;
  padding: 0 0 8px;
}

.files li {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 2px 16px;
}

.files li:hover {
  background: var(--bg-hover);
}

.status {
  flex: none;
  width: 14px;
  font-family: var(--mono);
  font-size: 11px;
  font-weight: 600;
  text-align: center;
}

.s-A {
  color: var(--ok);
}

.s-D {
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

.path {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  direction: rtl;
  text-align: left;
}

.open {
  flex: none;
  font-size: 11px;
  padding: 1px 6px;
  visibility: hidden;
}

.files li:hover .open {
  visibility: visible;
}
</style>
