<script setup lang="ts">
import { computed, ref, watch } from "vue";
import type { MergePreview, OperationState } from "../api";
import { useEscapeLayer } from "../layers";
import { api, errorText } from "../api";
import { storeToRefs } from "pinia";
import { useSettingsStore } from "../stores/settings";

const { ideName } = storeToRefs(useSettingsStore());

const props = defineProps<{ repo: string; source: string; target: string; targets: string[] }>();
const emit = defineEmits<{ close: []; merged: [state: OperationState] }>();

const target = ref(props.target);
const preview = ref<MergePreview | null>(null);
const message = ref("");
const touched = ref(false);
const loading = ref(false);
const busy = ref(false);
useEscapeLayer(() => !busy.value && emit("close"));
const error = ref<string | null>(null);

let token = 0;
watch(
  target,
  async (t) => {
    const mine = ++token;
    loading.value = true;
    error.value = null;
    try {
      const p = await api.mergePreview(props.repo, props.source, t);
      if (mine !== token) return;
      preview.value = p;
      if (!touched.value) message.value = p.message;
    } catch (e) {
      if (mine === token) {
        preview.value = null;
        error.value = errorText(e);
      }
    } finally {
      if (mine === token) loading.value = false;
    }
  },
  { immediate: true },
);

const command = computed(() => {
  const msg = message.value.split("\n")[0].replace(/"/g, '\\"');
  return preview.value?.targetCheckedOut
    ? `git merge --no-ff -m "${msg}" ${props.source}`
    : `git merge-tree ${target.value} ${props.source}, git commit-tree, git update-ref refs/heads/${target.value}`;
});

// Conflicts on a branch that is not checked out can only be resolved after switching to it.
const needsSwitch = computed(() => !!preview.value && preview.value.conflicts.length > 0 && !preview.value.targetCheckedOut);

async function merge(switchFirst = false) {
  busy.value = true;
  error.value = null;
  try {
    if (switchFirst) await api.switchBranch(props.repo, target.value);
    const state = await api.mergeBranch(props.repo, props.source, target.value, message.value);
    emit("merged", state);
  } catch (e) {
    error.value = errorText(e);
    if (switchFirst) emit("merged", await api.operationState(props.repo));
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="backdrop" @mousedown.self="!busy && emit('close')">
    <div class="dialog" role="dialog" aria-label="Merge branch">
      <header>
        <h2>Merge {{ source }}</h2>
        <label class="target">
          into
          <select v-model="target" :disabled="busy">
            <option v-for="t in targets" :key="t" :value="t">{{ t }}</option>
          </select>
          with a merge commit
        </label>
      </header>

      <div class="body">
        <p v-if="loading" class="muted">Checking...</p>
        <template v-else-if="preview">
          <p v-if="preview.alreadyMerged">{{ target }} already contains everything on {{ source }}.</p>
          <p v-else>
            Brings {{ preview.commits }} {{ preview.commits === 1 ? "commit" : "commits" }} from {{ source }} into
            {{ target }}.
            <span v-if="!preview.targetCheckedOut" class="muted">
              {{ target }} is not checked out; the merge is made without touching your files.
            </span>
          </p>
          <div v-if="preview.conflicts.length" class="conflicts">
            <p v-if="preview.targetCheckedOut">
              Conflicts expected in {{ preview.conflicts.length }}
              {{ preview.conflicts.length === 1 ? "file" : "files" }}. The merge will stop so you can resolve them in
              {{ ideName }}, then Continue.
            </p>
            <p v-else>
              Conflicts in {{ preview.conflicts.length }} {{ preview.conflicts.length === 1 ? "file" : "files" }}. To
              resolve them, switch to {{ target }} and merge there.
            </p>
            <ul>
              <li v-for="f in preview.conflicts" :key="f" class="mono">{{ f }}</li>
            </ul>
          </div>
          <label v-if="!preview.alreadyMerged" class="message">
            <span class="muted">Merge commit message</span>
            <textarea v-model="message" rows="3" :disabled="busy" @input="touched = true" />
          </label>
          <p v-if="!preview.alreadyMerged" class="command mono muted" :title="command">{{ command }}</p>
        </template>
      </div>

      <p v-if="error" class="error">{{ error }}</p>

      <footer>
        <span class="spacer muted small">Undo is available afterwards.</span>
        <button :disabled="busy" @click="emit('close')">Cancel</button>
        <button
          v-if="needsSwitch"
          class="primary"
          :disabled="busy || loading"
          :title="`git switch ${target}, then git merge --no-ff ${source}`"
          @click="merge(true)"
        >
          Switch to {{ target }} and merge
        </button>
        <button
          v-else
          class="primary"
          :disabled="busy || loading || !preview || preview.alreadyMerged || !message.trim()"
          @click="merge()"
        >
          {{ busy ? "Merging..." : `Merge into ${target}` }}
        </button>
      </footer>
    </div>
  </div>
</template>

<style scoped>
.backdrop {
  position: fixed;
  inset: 0;
  z-index: 50;
  display: grid;
  place-items: center;
  background: var(--backdrop);
}

.dialog {
  display: flex;
  flex-direction: column;
  width: min(35rem, 94vw);
  max-height: 88vh;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: 0.625rem;
  box-shadow: var(--shadow-dialog);
}

header {
  padding: 1rem 1.25rem 0.25rem;
}

h2 {
  margin: 0 0 0.375rem;
  font-size: 1rem;
}

.target select {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.125rem 0.25rem;
  margin: 0 0.25rem;
}

.body {
  overflow: auto;
  padding: 0.25rem 1.25rem 0.75rem;
}

.conflicts {
  margin: 0.5rem 0;
  padding: 0.5rem 0.75rem;
  border-radius: var(--radius);
  background: var(--diff-del);
}

.conflicts p {
  margin: 0 0 0.25rem;
}

.conflicts ul {
  margin: 0;
  padding-left: 1.125rem;
}

.message {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
  margin-top: 0.625rem;
}

.message textarea {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.3125rem 0.5rem;
  resize: vertical;
  user-select: text;
}

.command {
  margin: 0.5rem 0 0;
  font-size: 0.75rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.error {
  color: var(--danger);
  margin: 0;
  padding: 0 1.25rem 0.5rem;
  white-space: pre-wrap;
  user-select: text;
}

footer {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.75rem 1.25rem;
  border-top: 0.0625rem solid var(--border);
}

.spacer {
  flex: 1;
}

.small {
  font-size: 0.75rem;
}
</style>
