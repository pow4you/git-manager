<script setup lang="ts">
import { computed, ref, watch } from "vue";
import type { MergePreview, OperationState } from "@/api";
import { useEscapeLayer } from "@/layers";
import { api, errorText } from "@/api";
import { useT } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { useSettingsStore } from "@/stores/settings";

const props = defineProps<{ request: DialogRequest<"merge"> }>();
const t = useT();
const dialogs = useDialogsStore();
const repo = useRepoStore();
const settings = useSettingsStore();
const repoPath = useReposStore().current?.path ?? "";
const source = props.request.source;
const targets = computed(() => repo.localBranches.filter((b) => b !== source));
const close = () => dialogs.close(props.request);

const target = ref(props.request.target);
const preview = ref<MergePreview | null>(null);
const message = ref("");
const touched = ref(false);
const loading = ref(false);
const busy = ref(false);
useEscapeLayer(() => !busy.value && close());
const error = ref<string | null>(null);

let token = 0;
watch(
  target,
  async (into) => {
    const mine = ++token;
    loading.value = true;
    error.value = null;
    try {
      const p = await api.mergePreview(repoPath, source, into);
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
    ? `git merge --no-ff -m "${msg}" ${source}`
    : `git merge-tree ${target.value} ${source}, git commit-tree, git update-ref refs/heads/${target.value}`;
});

// Conflicts on a branch that is not checked out can only be resolved after switching to it.
const needsSwitch = computed(() => !!preview.value && preview.value.conflicts.length > 0 && !preview.value.targetCheckedOut);

function merged(state: OperationState) {
  close();
  void useOperationsStore().merged(state, source, target.value);
}

async function merge(switchFirst = false) {
  busy.value = true;
  error.value = null;
  try {
    if (switchFirst) await api.switchBranch(repoPath, target.value);
    merged(await api.mergeBranch(repoPath, source, target.value, message.value));
  } catch (e) {
    error.value = errorText(e);
    if (switchFirst) merged(await api.operationState(repoPath));
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="backdrop" @mousedown.self="!busy && close()">
    <div class="dialog" role="dialog" :aria-label="t('dialogs.merge.aria')">
      <header>
        <h2>{{ t("dialogs.merge.title", { source }) }}</h2>
        <i18n-t keypath="dialogs.merge.into" tag="label" class="target">
          <template #target>
            <select v-model="target" :disabled="busy">
              <option v-for="b in targets" :key="b" :value="b">{{ b }}</option>
            </select>
          </template>
        </i18n-t>
      </header>

      <div class="body">
        <p v-if="loading" class="muted">{{ t("dialogs.merge.checking") }}</p>
        <template v-else-if="preview">
          <p v-if="preview.alreadyMerged">{{ t("dialogs.merge.alreadyMerged", { target, source }) }}</p>
          <p v-else>
            {{ t("dialogs.merge.brings", { source, target }, preview.commits) }}
            <span v-if="!preview.targetCheckedOut" class="muted">{{ t("dialogs.merge.notCheckedOut", { target }) }}</span>
          </p>
          <div v-if="preview.conflicts.length" class="conflicts">
            <p v-if="preview.targetCheckedOut">
              {{ t("dialogs.merge.conflictsHere", { ide: settings.ideName }, preview.conflicts.length) }}
            </p>
            <p v-else>{{ t("dialogs.merge.conflictsElsewhere", { target }, preview.conflicts.length) }}</p>
            <ul>
              <li v-for="f in preview.conflicts" :key="f" class="mono">{{ f }}</li>
            </ul>
          </div>
          <label v-if="!preview.alreadyMerged" class="message">
            <span class="muted">{{ t("dialogs.merge.message") }}</span>
            <textarea v-model="message" rows="3" :disabled="busy" @input="touched = true" />
          </label>
          <p v-if="!preview.alreadyMerged" class="command mono muted" :title="command">{{ command }}</p>
        </template>
      </div>

      <p v-if="error" class="error">{{ error }}</p>

      <footer>
        <span class="spacer muted small">{{ t("common.undoNote") }}</span>
        <button :disabled="busy" @click="close">{{ t("common.cancel") }}</button>
        <button
          v-if="needsSwitch"
          class="primary"
          :disabled="busy || loading"
          :title="`git switch ${target}, then git merge --no-ff ${source}`"
          @click="merge(true)"
        >
          {{ t("dialogs.merge.switchAndMerge", { target }) }}
        </button>
        <button
          v-else
          class="primary"
          :disabled="busy || loading || !preview || preview.alreadyMerged || !message.trim()"
          @click="merge()"
        >
          {{ busy ? t("dialogs.merge.merging") : t("dialogs.merge.mergeInto", { target }) }}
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
