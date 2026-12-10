<script setup lang="ts">
// New branch (from the current branch, any branch, or a commit picked in the graph) and rename.
// The name is checked live with git's own rules; existing names are flagged.
import { computed, onMounted, ref, watch } from "vue";
import { api, errorText } from "../api";
import DialogShell from "./DialogShell.vue";

const props = defineProps<{
  repo: string;
  mode: "create" | "rename";
  /** Rename: the branch's current name. */
  from?: string;
  /** Create: where it starts, a branch name or a commit hash. */
  start?: string;
  /** Create: label for a commit start point, e.g. "abc1234 Add search". */
  commitLabel?: string;
  /** Create: a commit subject to suggest a name from, by the repository's naming rule. */
  suggestFrom?: string;
  /** Local and remote branch names to start from. */
  branches: string[];
  current: string | null;
  /** Create: local branch names that can be its parent. */
  locals?: string[];
  /** Create: the parent branch to start with. */
  parent?: string;
}>();
const emit = defineEmits<{ close: []; done: [message: string] }>();

const name = ref(props.mode === "rename" ? (props.from ?? "") : "");
const start = ref(props.start ?? props.current ?? props.branches[0] ?? "HEAD");
const switchTo = ref(true);
const parent = ref(props.parent ?? "");
// A child starts from its parent unless another start was picked.
watch(parent, (p, old) => {
  if (p && !isCommit.value && (start.value === old || start.value === props.current)) start.value = p;
});
const problem = ref<string | null>(null);
const checking = ref(false);
const busy = ref(false);
const error = ref<string | null>(null);
const input = ref<HTMLInputElement | null>(null);

onMounted(async () => {
  input.value?.focus();
  input.value?.select();
  if (props.mode === "create" && props.suggestFrom) {
    const suggested = await api.branchNameFor(props.repo, props.suggestFrom).catch(() => "");
    // Only while nothing was typed yet.
    if (suggested && !name.value) {
      name.value = suggested;
      input.value?.select();
    }
  }
});

// Ask git after a short pause in typing; the newest answer wins.
let timer = 0;
let token = 0;
watch(
  name,
  (value) => {
    clearTimeout(timer);
    checking.value = true;
    const mine = ++token;
    timer = window.setTimeout(async () => {
      const p = await api.branchNameProblem(props.repo, value.trim(), props.mode === "rename" ? props.from! : null).catch(() => null);
      if (mine !== token) return;
      problem.value = value.trim() || props.mode === "rename" ? p : null;
      checking.value = false;
    }, 150);
  },
  { immediate: true },
);

const isCommit = computed(() => !!props.commitLabel);
const startOptions = computed(() => {
  const list = props.branches.filter((b) => b !== props.current);
  return props.current ? [props.current, ...list] : list;
});
const unchanged = computed(() => props.mode === "rename" && name.value.trim() === props.from);
const canSubmit = computed(() => !busy.value && !checking.value && !problem.value && !!name.value.trim() && !unchanged.value);

const command = computed(() => {
  const n = name.value.trim() || "<name>";
  if (props.mode === "rename") return `git branch -m ${props.from} ${n}`;
  const s = isCommit.value ? start.value.slice(0, 7) : start.value;
  return switchTo.value ? `git switch -c ${n} ${s}` : `git branch ${n} ${s}`;
});

async function submit() {
  if (!canSubmit.value) return;
  busy.value = true;
  error.value = null;
  try {
    const n = name.value.trim();
    const msg =
      props.mode === "rename"
        ? await api.renameBranch(props.repo, props.from!, n)
        : await api.createBranch(props.repo, n, start.value, switchTo.value, parent.value || null);
    emit("done", msg);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <DialogShell :title="mode === 'rename' ? `Rename ${from}` : 'New branch'" :busy="busy" :error="error" @close="emit('close')">
    <form id="branch-form" @submit.prevent="submit">
      <label class="field">
        <span class="muted">Name</span>
        <input ref="input" v-model="name" type="text" spellcheck="false" autocomplete="off" :disabled="busy" />
        <span v-if="problem" class="problem">{{ problem }}</span>
      </label>
      <template v-if="mode === 'create'">
        <label class="field">
          <span class="muted">Start from</span>
          <select v-model="start" :disabled="busy">
            <option v-if="isCommit" :value="start">Commit {{ commitLabel }}</option>
            <option v-for="b in startOptions" :key="b" :value="b">
              {{ b }}{{ b === current ? " (current branch)" : "" }}
            </option>
          </select>
        </label>
        <label v-if="locals?.length" class="field">
          <span class="muted">Parent branch</span>
          <select v-model="parent" :disabled="busy" title="Where it shows in the sidebar and merges into from the branch menu">
            <option value="">None (top level)</option>
            <option v-for="b in locals" :key="b" :value="b">{{ b }}</option>
          </select>
        </label>
        <label class="check">
          <input v-model="switchTo" type="checkbox" :disabled="busy" />
          Switch to it
          <span class="muted hint">(uncommitted changes come along)</span>
        </label>
      </template>
      <p class="command">{{ command }}</p>
    </form>
    <template #note>Undo is available afterwards.</template>
    <template #footer>
      <button type="button" :disabled="busy" @click="emit('close')">Cancel</button>
      <button class="primary" type="submit" form="branch-form" :disabled="!canSubmit">
        {{ mode === "rename" ? "Rename" : switchTo ? "Create and switch" : "Create branch" }}
      </button>
    </template>
  </DialogShell>
</template>
