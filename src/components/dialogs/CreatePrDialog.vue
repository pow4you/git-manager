<script setup lang="ts">
import { ref, watch } from "vue";
import type { PrDraft } from "@/api";
import { useEscapeLayer } from "@/layers";
import { api, errorText } from "@/api";
import { useT } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useGithubStore } from "@/stores/github";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";

const props = defineProps<{ request: DialogRequest<"createPr"> }>();
const t = useT();
const dialogs = useDialogsStore();
const github = useGithubStore();
const repo = useRepoStore();
const repoPath = useReposStore().current?.path ?? "";
const branch = props.request.branch;
const bases = github.prBases(branch);
const repoName = (github.status?.repo?.webUrl ?? "").replace("https://github.com/", "");
const close = () => dialogs.close(props.request);

const base = ref(bases[0] ?? "main");
const draft = ref<PrDraft | null>(null);
const title = ref("");
const body = ref("");
const asDraft = ref(false);
const touched = ref(false);
const loading = ref(false);
const busy = ref(false);
useEscapeLayer(() => !busy.value && close());
const step = ref("");
const error = ref<string | null>(null);

let token = 0;
watch(
  base,
  async (b) => {
    const mine = ++token;
    loading.value = true;
    error.value = null;
    try {
      const d = await api.prDraft(repoPath, branch, b);
      if (mine !== token) return;
      draft.value = d;
      if (!touched.value) {
        title.value = d.title;
        body.value = d.body;
      }
    } catch (e) {
      if (mine === token) error.value = errorText(e);
    } finally {
      if (mine === token) loading.value = false;
    }
  },
  { immediate: true },
);

async function create() {
  if (!draft.value) return;
  busy.value = true;
  error.value = null;
  try {
    if (draft.value.unpushed > 0 || !draft.value.onRemote) {
      step.value = t("dialogs.createPr.pushing", { branch });
      await api.pushBranch(repoPath, branch);
      void repo.refresh();
    }
    step.value = t("dialogs.createPr.opening");
    const pr = await api.createPr(repoPath, branch, base.value, title.value, body.value, asDraft.value);
    close();
    useNoticesStore().say(t("operations.prOpened", { number: pr.number, title: pr.title }), { url: pr.url });
    await repo.refresh();
    await github.load();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
    step.value = "";
  }
}
</script>

<template>
  <div class="backdrop" @mousedown.self="!busy && close()">
    <div class="dialog" role="dialog" :aria-label="t('dialogs.createPr.aria')">
      <header>
        <h2>{{ t("dialogs.createPr.title", { branch }) }}</h2>
        <i18n-t keypath="dialogs.createPr.into" tag="label" class="base">
          <template #base>
            <select v-model="base" :disabled="busy">
              <option v-for="b in bases" :key="b" :value="b">{{ b }}</option>
            </select>
          </template>
          <template #repo><span class="mono">{{ repoName }}</span></template>
        </i18n-t>
      </header>

      <div class="body">
        <p v-if="loading" class="muted">{{ t("dialogs.createPr.checking") }}</p>
        <template v-else-if="draft">
          <p v-if="draft.commits === 0" class="warn">{{ t("dialogs.createPr.noCommits", { base, branch }) }}</p>
          <p v-else class="muted">
            {{ t("dialogs.createPr.commits", draft.commits) }}
            <i18n-t v-if="!draft.onRemote" keypath="dialogs.createPr.notOnRemote" tag="span">
              <template #branch>{{ branch }}</template>
              <template #remote>{{ draft.remote }}</template>
              <template #command><span class="mono">git push --set-upstream {{ draft.remote }} {{ branch }}</span></template>
            </i18n-t>
            <template v-else-if="draft.unpushed">
              {{ t("dialogs.createPr.unpushed", { remote: draft.remote }, draft.unpushed) }}
            </template>
          </p>
          <label class="field">
            <span class="muted">{{ t("dialogs.createPr.titleField") }}</span>
            <input v-model="title" :disabled="busy" @input="touched = true" />
          </label>
          <label class="field">
            <span class="muted">{{ t("dialogs.createPr.description") }}</span>
            <textarea v-model="body" rows="6" :disabled="busy" @input="touched = true" />
          </label>
          <label class="check">
            <input v-model="asDraft" type="checkbox" :disabled="busy" />
            {{ t("dialogs.createPr.asDraft") }}
          </label>
        </template>
      </div>

      <p v-if="error" class="error">{{ error }}</p>

      <footer>
        <span class="spacer muted small">{{ step }}</span>
        <button :disabled="busy" @click="close">{{ t("common.cancel") }}</button>
        <button
          class="primary"
          :disabled="busy || loading || !draft || draft.commits === 0 || !title.trim()"
          @click="create"
        >
          {{ draft && (draft.unpushed || !draft.onRemote) ? t("dialogs.createPr.pushAndCreate") : t("dialogs.createPr.create") }}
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
  width: min(37.5rem, 94vw);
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

select,
input:not([type="checkbox"]),
textarea {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.25rem 0.5rem;
  user-select: text;
}

.base select {
  margin: 0 0.25rem;
  padding: 0.125rem 0.25rem;
}

.body {
  overflow: auto;
  padding: 0.25rem 1.25rem 0.75rem;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
  margin-top: 0.625rem;
}

textarea {
  resize: vertical;
}

.check {
  display: flex;
  align-items: center;
  gap: 0.375rem;
  margin-top: 0.625rem;
}

.warn {
  color: var(--danger);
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
