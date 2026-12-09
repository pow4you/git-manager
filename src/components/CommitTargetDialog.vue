<script setup lang="ts">
// Move or copy one commit to another local branch.
import { computed, ref } from "vue";
import type { OperationState } from "../api";
import { api, errorText } from "../api";
import DialogShell from "./DialogShell.vue";

const props = defineProps<{
  repo: string;
  mode: "move" | "copy";
  hash: string;
  subject: string;
  branches: string[];
  current: string | null;
}>();
const emit = defineEmits<{ close: []; done: [message: string, state: OperationState | null] }>();

// Moving takes the commit off the current branch, so the current branch is not a target.
const targets = computed(() => (props.mode === "move" ? props.branches.filter((b) => b !== props.current) : props.branches));
const target = ref(targets.value.find((b) => b !== props.current) ?? targets.value[0] ?? "");
const busy = ref(false);
const error = ref<string | null>(null);
const short = props.hash.slice(0, 7);

const explanation = computed(() => {
  if (props.mode === "move")
    return `"${props.subject}" is copied onto ${target.value} and taken out of ${props.current}; the commits after it on ${props.current} are rewritten. Both happen together or not at all, without touching other files.`;
  if (target.value === props.current)
    return `${target.value} is checked out, so this runs git cherry-pick. On conflicts it stops so you can resolve them in your IDE, then Continue.`;
  return `A copy of "${props.subject}" is added on top of ${target.value}. ${target.value} is not checked out, so your files are not touched.`;
});
const command = computed(() =>
  props.mode === "move"
    ? `git merge-tree + git commit-tree onto ${target.value}; git reset --keep (on ${props.current})`
    : target.value === props.current
      ? `git cherry-pick ${short}`
      : `git merge-tree + git commit-tree onto ${target.value}; git update-ref`,
);

async function submit() {
  if (!target.value || busy.value) return;
  busy.value = true;
  error.value = null;
  try {
    if (props.mode === "move") {
      emit("done", await api.moveCommit(props.repo, props.hash, target.value), null);
    } else {
      const state = await api.copyCommit(props.repo, props.hash, target.value);
      emit("done", state.conflicted.length ? "" : `Copied the commit to ${target.value}.`, state);
    }
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <DialogShell
    :title="`${mode === 'move' ? 'Move' : 'Copy'} ${short} to a branch`"
    :busy="busy"
    :error="error"
    @close="emit('close')"
  >
    <p class="muted">{{ subject }}</p>
    <label v-if="targets.length" class="field">
      <span class="muted">Branch</span>
      <select v-model="target" :disabled="busy">
        <option v-for="b in targets" :key="b" :value="b">{{ b }}{{ b === current ? " (current branch)" : "" }}</option>
      </select>
    </label>
    <p v-else class="warning">There is no other local branch. Create one first.</p>
    <p v-if="target">{{ explanation }}</p>
    <p v-if="target" class="command">{{ command }}</p>
    <template #note>Undo is available afterwards.</template>
    <template #footer>
      <button :disabled="busy" @click="emit('close')">Cancel</button>
      <button class="primary" :disabled="busy || !target" @click="submit">
        {{ busy ? "Working..." : mode === "move" ? `Move to ${target}` : `Copy to ${target}` }}
      </button>
    </template>
  </DialogShell>
</template>
