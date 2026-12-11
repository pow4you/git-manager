<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import type { Candidate, Outcome, Target } from "@/api";
import { useEscapeLayer } from "@/layers";
import { api, describeDeletion, errorText, relativeTime } from "@/api";
import { useT } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { useSettingsStore } from "@/stores/settings";
import { useUiStore } from "@/stores/ui";

const props = defineProps<{ request: DialogRequest<"cleanup"> }>();
const t = useT();
const dialogs = useDialogsStore();
const repo = useRepoStore();
const repoPath = useReposStore().current?.path ?? "";
const staleDays = useSettingsStore().staleDays;
const close = () => dialogs.close(props.request);

function openSettings() {
  close();
  useUiStore().openSettings("general");
}

const loading = ref(true);
const busy = ref(false);
useEscapeLayer(() => !busy.value && close());
const error = ref<string | null>(null);
const candidates = ref<Candidate[]>([]);
const mergedInto = ref<string | null>(null);
const selected = ref(new Set<string>());
const outcomes = ref<(Outcome & { restored?: string; restoreError?: string })[] | null>(null);

const key = (x: Target) => `${x.kind}:${x.remote ?? ""}:${x.branch}`;

async function load() {
  loading.value = true;
  error.value = null;
  try {
    const result = await api.cleanupCandidates(repoPath, staleDays);
    candidates.value = result.candidates;
    mergedInto.value = result.mergedInto;
    selected.value = new Set(result.candidates.filter((c) => c.preselect).map((c) => key(c.target)));
  } catch (e) {
    error.value = errorText(e);
  } finally {
    loading.value = false;
  }
}
onMounted(load);


const local = computed(() => candidates.value.filter((c) => c.target.kind === "local"));
const remote = computed(() => candidates.value.filter((c) => c.target.kind === "remote"));
const chosen = computed(() => candidates.value.filter((c) => selected.value.has(key(c.target))));
const commands = computed(() => chosen.value.map((c) => describeDeletion(c.target)));
const remoteCount = computed(() => chosen.value.filter((c) => c.target.kind === "remote").length);

function toggle(c: Candidate) {
  const k = key(c.target);
  const next = new Set(selected.value);
  if (next.has(k)) next.delete(k);
  else next.add(k);
  selected.value = next;
}

function setAll(list: Candidate[], on: boolean) {
  const next = new Set(selected.value);
  for (const c of list) {
    if (on) next.add(key(c.target));
    else next.delete(key(c.target));
  }
  selected.value = next;
}

async function run() {
  busy.value = true;
  error.value = null;
  try {
    outcomes.value = await api.deleteBranches(
      repoPath,
      chosen.value.map((c) => c.target),
    );
    void repo.refresh();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

async function restore(o: NonNullable<typeof outcomes.value>[number]) {
  busy.value = true;
  try {
    o.restored = await api.restoreBranch(repoPath, o.target);
    o.restoreError = undefined;
    void repo.refresh();
  } catch (e) {
    o.restoreError = errorText(e);
  } finally {
    busy.value = false;
  }
}

const label = (x: Target) => (x.kind === "remote" ? `${x.remote}/${x.branch}` : x.branch);
</script>

<template>
  <div class="backdrop" @mousedown.self="!busy && close()">
    <div class="dialog" role="dialog" :aria-label="t('dialogs.cleanup.title')">
      <header>
        <h2>{{ t("dialogs.cleanup.title") }}</h2>
        <i18n-t keypath="dialogs.cleanup.explained" tag="p" class="muted">
          <template #base><strong>{{ mergedInto ?? t("dialogs.cleanup.defaultBranch") }}</strong></template>
          <template #days>{{ staleDays }}</template>
          <template #settings>
            <button class="link" :disabled="busy" @click="openSettings">{{ t("dialogs.cleanup.changeInSettings") }}</button>
          </template>
        </i18n-t>
      </header>

      <div v-if="outcomes" class="body">
        <h3>{{ t("dialogs.cleanup.result") }}</h3>
        <ul class="list">
          <li v-for="o in outcomes" :key="key(o.target)" :class="{ failed: !o.ok }">
            <span class="name">{{ label(o.target) }}</span>
            <span class="msg" :class="o.ok ? 'muted' : 'error'">{{ o.restored ?? o.restoreError ?? o.message }}</span>
            <button v-if="o.ok && !o.restored" :disabled="busy" @click="restore(o)">{{ t("dialogs.cleanup.restore") }}</button>
          </li>
        </ul>
        <p class="muted small">{{ t("dialogs.cleanup.restoreExplained") }}</p>
      </div>

      <div v-else class="body">
        <div v-if="loading" class="muted">{{ t("dialogs.cleanup.looking") }}</div>
        <template v-else>
          <div v-if="candidates.length === 0" class="muted">{{ t("dialogs.cleanup.nothing") }}</div>
          <section v-if="local.length">
            <h3>
              {{ t("dialogs.cleanup.local") }}
              <button class="link" @click="setAll(local, true)">{{ t("dialogs.cleanup.all") }}</button>
              <button class="link" @click="setAll(local, false)">{{ t("dialogs.cleanup.none") }}</button>
            </h3>
            <ul class="list">
              <li v-for="c in local" :key="key(c.target)" @click="toggle(c)">
                <input type="checkbox" :checked="selected.has(key(c.target))" @click.stop="toggle(c)" />
                <span class="name">{{ c.name }}</span>
                <span class="badge" :class="c.reason">{{ t(`dialogs.cleanup.reason.${c.reason}`) }}</span>
                <span class="muted when">{{ relativeTime(c.lastCommit) }}</span>
              </li>
            </ul>
          </section>
          <section v-if="remote.length">
            <h3>
              {{ t("dialogs.cleanup.remote") }}
              <button class="link" @click="setAll(remote, true)">{{ t("dialogs.cleanup.all") }}</button>
              <button class="link" @click="setAll(remote, false)">{{ t("dialogs.cleanup.none") }}</button>
            </h3>
            <ul class="list">
              <li v-for="c in remote" :key="key(c.target)" @click="toggle(c)">
                <input type="checkbox" :checked="selected.has(key(c.target))" @click.stop="toggle(c)" />
                <span class="name">{{ c.name }}</span>
                <span class="badge" :class="c.reason">{{ t(`dialogs.cleanup.reason.${c.reason}`) }}</span>
                <span class="muted when">{{ relativeTime(c.lastCommit) }}</span>
              </li>
            </ul>
          </section>
          <section v-if="commands.length" class="commands">
            <h3>{{ t("dialogs.cleanup.willRun") }}</h3>
            <pre class="mono">{{ commands.join("\n") }}</pre>
            <p v-if="remoteCount" class="muted small">{{ t("dialogs.cleanup.remoteWarning") }}</p>
          </section>
        </template>
      </div>

      <p v-if="error" class="error">{{ error }}</p>

      <footer>
        <template v-if="outcomes">
          <button class="primary" :disabled="busy" @click="close">{{ t("common.done") }}</button>
        </template>
        <template v-else>
          <button :disabled="busy" @click="close">{{ t("common.cancel") }}</button>
          <button class="danger" :disabled="busy || chosen.length === 0" @click="run">
            {{ busy ? t("dialogs.cleanup.deleting") : t("dialogs.cleanup.delete", chosen.length) }}
          </button>
        </template>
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
  width: min(40rem, 92vw);
  max-height: 86vh;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: 0.625rem;
  box-shadow: var(--shadow-dialog);
}

header {
  padding: 1rem 1.25rem 0.5rem;
}

h2 {
  margin: 0 0 0.375rem;
  font-size: 1rem;
}

header p {
  margin: 0;
}

.body {
  flex: 1;
  overflow: auto;
  padding: 0.25rem 1.25rem 0.75rem;
}

h3 {
  display: flex;
  align-items: baseline;
  gap: 0.5rem;
  margin: 0.875rem 0 0.25rem;
  font-size: 0.75rem;
  font-weight: 600;
}

h3 .link {
  font-size: 0.75rem;
  font-weight: normal;
}

.list {
  list-style: none;
  margin: 0;
  padding: 0;
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
}

.list li {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.3125rem 0.625rem;
  cursor: default;
}

.list li + li {
  border-top: 0.0625rem solid var(--border);
}

.list li:hover {
  background: var(--bg-hover);
}

.name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.when {
  width: 6.875rem;
  text-align: right;
  font-size: 0.75rem;
}

.msg {
  font-size: 0.75rem;
  max-width: 55%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.commands pre {
  margin: 0;
  padding: 0.5rem 0.625rem;
  background: var(--bg-subtle);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  white-space: pre-wrap;
  user-select: text;
}

.small {
  font-size: 0.75rem;
}

.error {
  color: var(--danger);
  margin: 0;
  padding: 0 1.25rem 0.5rem;
  white-space: pre-wrap;
}

.msg.error {
  padding: 0;
}

footer {
  display: flex;
  justify-content: flex-end;
  gap: 0.5rem;
  padding: 0.75rem 1.25rem;
  border-top: 0.0625rem solid var(--border);
}
</style>
