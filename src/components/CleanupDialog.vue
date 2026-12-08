<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import type { Candidate, Outcome, Target } from "../api";
import { api, describeDeletion, errorText, relativeTime } from "../api";

const props = defineProps<{ repo: string; staleDays: number }>();
const emit = defineEmits<{ close: []; changed: []; "update:staleDays": [days: number] }>();

const loading = ref(true);
const busy = ref(false);
const error = ref<string | null>(null);
const candidates = ref<Candidate[]>([]);
const mergedInto = ref<string | null>(null);
const selected = ref(new Set<string>());
const outcomes = ref<(Outcome & { restored?: string; restoreError?: string })[] | null>(null);
const days = ref(props.staleDays);

const key = (t: Target) => `${t.kind}:${t.remote ?? ""}:${t.branch}`;

async function load() {
  loading.value = true;
  error.value = null;
  try {
    const result = await api.cleanupCandidates(props.repo, days.value);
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

watch(days, (d) => {
  if (!Number.isFinite(d) || d < 1) return;
  emit("update:staleDays", d);
  void load();
});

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
      props.repo,
      chosen.value.map((c) => c.target),
    );
    emit("changed");
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

async function restore(o: NonNullable<typeof outcomes.value>[number]) {
  busy.value = true;
  try {
    o.restored = await api.restoreBranch(props.repo, o.target);
    o.restoreError = undefined;
    emit("changed");
  } catch (e) {
    o.restoreError = errorText(e);
  } finally {
    busy.value = false;
  }
}

const label = (t: Target) => (t.kind === "remote" ? `${t.remote}/${t.branch}` : t.branch);
</script>

<template>
  <div class="backdrop" @mousedown.self="!busy && emit('close')">
    <div class="dialog" role="dialog" aria-label="Clean up branches">
      <header>
        <h2>Clean up branches</h2>
        <p class="muted">
          Merged means fully contained in <strong>{{ mergedInto ?? "the default branch" }}</strong>.
          Stale remote branches have had no commits for
          <input v-model.number="days" type="number" min="1" :disabled="busy || !!outcomes" /> days and are not
          selected by default.
        </p>
      </header>

      <div v-if="outcomes" class="body">
        <h3>Result</h3>
        <ul class="list">
          <li v-for="o in outcomes" :key="key(o.target)" :class="{ failed: !o.ok }">
            <span class="name">{{ label(o.target) }}</span>
            <span class="msg" :class="o.ok ? 'muted' : 'error'">{{ o.restored ?? o.restoreError ?? o.message }}</span>
            <button v-if="o.ok && !o.restored" :disabled="busy" @click="restore(o)">Restore</button>
          </li>
        </ul>
        <p class="muted small">
          Restore recreates the branch at the commit it pointed to. It works as long as git has not
          garbage-collected that commit, which takes weeks for unreachable commits.
        </p>
      </div>

      <div v-else class="body">
        <div v-if="loading" class="muted">Looking for branches...</div>
        <template v-else>
          <div v-if="candidates.length === 0" class="muted">Nothing to clean up.</div>
          <section v-if="local.length">
            <h3>
              Local branches
              <button class="link" @click="setAll(local, true)">all</button>
              <button class="link" @click="setAll(local, false)">none</button>
            </h3>
            <ul class="list">
              <li v-for="c in local" :key="key(c.target)" @click="toggle(c)">
                <input type="checkbox" :checked="selected.has(key(c.target))" @click.stop="toggle(c)" />
                <span class="name">{{ c.name }}</span>
                <span class="badge" :class="c.reason">{{ c.reason }}</span>
                <span class="muted when">{{ relativeTime(c.lastCommit) }}</span>
              </li>
            </ul>
          </section>
          <section v-if="remote.length">
            <h3>
              Remote branches
              <button class="link" @click="setAll(remote, true)">all</button>
              <button class="link" @click="setAll(remote, false)">none</button>
            </h3>
            <ul class="list">
              <li v-for="c in remote" :key="key(c.target)" @click="toggle(c)">
                <input type="checkbox" :checked="selected.has(key(c.target))" @click.stop="toggle(c)" />
                <span class="name">{{ c.name }}</span>
                <span class="badge" :class="c.reason">{{ c.reason }}</span>
                <span class="muted when">{{ relativeTime(c.lastCommit) }}</span>
              </li>
            </ul>
          </section>
          <section v-if="commands.length" class="commands">
            <h3>Will run</h3>
            <pre class="mono">{{ commands.join("\n") }}</pre>
            <p v-if="remoteCount" class="muted small">
              Remote deletions change the remote for everyone. Each push is refused if the branch moved since it was
              last fetched.
            </p>
          </section>
        </template>
      </div>

      <p v-if="error" class="error">{{ error }}</p>

      <footer>
        <template v-if="outcomes">
          <button class="primary" :disabled="busy" @click="emit('close')">Done</button>
        </template>
        <template v-else>
          <button :disabled="busy" @click="emit('close')">Cancel</button>
          <button class="danger" :disabled="busy || chosen.length === 0" @click="run">
            {{ busy ? "Deleting..." : `Delete ${chosen.length} ${chosen.length === 1 ? "branch" : "branches"}` }}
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
  background: rgb(0 0 0 / 0.3);
}

.dialog {
  display: flex;
  flex-direction: column;
  width: min(640px, 92vw);
  max-height: 86vh;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: 10px;
  box-shadow: 0 16px 48px rgb(0 0 0 / 0.25);
}

header {
  padding: 16px 20px 8px;
}

h2 {
  margin: 0 0 6px;
  font-size: 16px;
}

header p {
  margin: 0;
}

.body {
  flex: 1;
  overflow: auto;
  padding: 4px 20px 12px;
}

h3 {
  display: flex;
  align-items: baseline;
  gap: 8px;
  margin: 14px 0 4px;
  font-size: 12px;
  font-weight: 600;
}

h3 .link {
  font-size: 12px;
  font-weight: normal;
}

.list {
  list-style: none;
  margin: 0;
  padding: 0;
  border: 1px solid var(--border);
  border-radius: var(--radius);
}

.list li {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 5px 10px;
  cursor: default;
}

.list li + li {
  border-top: 1px solid var(--border);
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
  width: 110px;
  text-align: right;
  font-size: 12px;
}

.msg {
  font-size: 12px;
  max-width: 55%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.commands pre {
  margin: 0;
  padding: 8px 10px;
  background: var(--bg-subtle);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  white-space: pre-wrap;
  user-select: text;
}

.small {
  font-size: 12px;
}

.error {
  color: var(--danger);
  margin: 0;
  padding: 0 20px 8px;
  white-space: pre-wrap;
}

.msg.error {
  padding: 0;
}

footer {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  padding: 12px 20px;
  border-top: 1px solid var(--border);
}
</style>
