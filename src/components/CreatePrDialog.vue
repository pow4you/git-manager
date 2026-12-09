<script setup lang="ts">
import { ref, watch } from "vue";
import type { PrDraft, PullRequest } from "../api";
import { useEscapeLayer } from "../layers";
import { api, errorText } from "../api";

const props = defineProps<{ repo: string; branch: string; base: string; bases: string[]; repoUrl: string }>();
const emit = defineEmits<{ close: []; created: [pr: PullRequest]; pushed: [] }>();

const base = ref(props.base);
const draft = ref<PrDraft | null>(null);
const title = ref("");
const body = ref("");
const asDraft = ref(false);
const touched = ref(false);
const loading = ref(false);
const busy = ref(false);
useEscapeLayer(() => !busy.value && emit("close"));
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
      const d = await api.prDraft(props.repo, props.branch, b);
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
      step.value = `Pushing ${props.branch}...`;
      await api.pushBranch(props.repo, props.branch);
      emit("pushed");
    }
    step.value = "Opening the pull request...";
    const pr = await api.createPr(props.repo, props.branch, base.value, title.value, body.value, asDraft.value);
    emit("created", pr);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
    step.value = "";
  }
}
</script>

<template>
  <div class="backdrop" @mousedown.self="!busy && emit('close')">
    <div class="dialog" role="dialog" aria-label="Create pull request">
      <header>
        <h2>Pull request for {{ branch }}</h2>
        <label class="base">
          into
          <select v-model="base" :disabled="busy">
            <option v-for="b in bases" :key="b" :value="b">{{ b }}</option>
          </select>
          on <span class="mono">{{ repoUrl.replace("https://github.com/", "") }}</span>
        </label>
      </header>

      <div class="body">
        <p v-if="loading" class="muted">Checking...</p>
        <template v-else-if="draft">
          <p v-if="draft.commits === 0" class="warn">{{ base }} already has every commit of {{ branch }}.</p>
          <p v-else class="muted">
            {{ draft.commits }} {{ draft.commits === 1 ? "commit" : "commits" }}.
            <template v-if="!draft.onRemote">
              {{ branch }} is not on {{ draft.remote }} yet; it is pushed first
              (<span class="mono">git push --set-upstream {{ draft.remote }} {{ branch }}</span>).
            </template>
            <template v-else-if="draft.unpushed">
              {{ draft.unpushed }} {{ draft.unpushed === 1 ? "commit is" : "commits are" }} not on {{ draft.remote }} yet;
              they are pushed first.
            </template>
          </p>
          <label class="field">
            <span class="muted">Title</span>
            <input v-model="title" :disabled="busy" @input="touched = true" />
          </label>
          <label class="field">
            <span class="muted">Description</span>
            <textarea v-model="body" rows="6" :disabled="busy" @input="touched = true" />
          </label>
          <label class="check">
            <input v-model="asDraft" type="checkbox" :disabled="busy" />
            Open as draft
          </label>
        </template>
      </div>

      <p v-if="error" class="error">{{ error }}</p>

      <footer>
        <span class="spacer muted small">{{ step }}</span>
        <button :disabled="busy" @click="emit('close')">Cancel</button>
        <button
          class="primary"
          :disabled="busy || loading || !draft || draft.commits === 0 || !title.trim()"
          @click="create"
        >
          {{ draft && (draft.unpushed || !draft.onRemote) ? "Push and create pull request" : "Create pull request" }}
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
