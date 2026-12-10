<script setup lang="ts">
// Put a branch under a parent branch (or back at the top). Only the grouping changes: no
// commits move.
import { computed, ref } from "vue";
import { api, errorText } from "../api";
import DialogShell from "./DialogShell.vue";

const props = defineProps<{
  repo: string;
  branch: string;
  locals: string[];
  /** Local branch to its parent branch. */
  parents: Record<string, string>;
}>();
const emit = defineEmits<{ close: []; done: [message: string] }>();

const current = props.parents[props.branch] ?? "";
const parent = ref(current);
const busy = ref(false);
const error = ref<string | null>(null);

/** Everything under the branch, which cannot become its parent. */
const below = computed(() => {
  const out = new Set<string>([props.branch]);
  let grew = true;
  while (grew) {
    grew = false;
    for (const [c, p] of Object.entries(props.parents))
      if (out.has(p) && !out.has(c)) {
        out.add(c);
        grew = true;
      }
  }
  return out;
});
const options = computed(() => props.locals.filter((b) => !below.value.has(b)));

async function submit() {
  busy.value = true;
  error.value = null;
  try {
    await api.setBranchParent(props.repo, props.branch, parent.value || null);
    emit("done", parent.value ? `${props.branch} is now under ${parent.value}.` : `${props.branch} is back at the top.`);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <DialogShell :title="`Parent branch of ${branch}`" :busy="busy" :error="error" @close="emit('close')">
    <label class="field">
      <span class="muted">Parent</span>
      <select v-model="parent" :disabled="busy">
        <option value="">None (top level)</option>
        <option v-for="b in options" :key="b" :value="b">{{ b }}</option>
      </select>
    </label>
    <p class="muted">
      Only the grouping changes: {{ branch }} shows under its parent, merges into it from the branch menu, and counts as
      merged once the parent has all of it. No commits move.
    </p>
    <p class="command">git config branch.{{ branch }}.gm-parent {{ parent || "--unset" }}</p>
    <template #footer>
      <button :disabled="busy" @click="emit('close')">Cancel</button>
      <button class="primary" :disabled="busy || parent === current" @click="submit">Save</button>
    </template>
  </DialogShell>
</template>
