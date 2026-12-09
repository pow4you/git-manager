<script setup lang="ts">
// Merge or rebase, for a pull whose branch and upstream have diverged, and for "Update from
// main". Expected conflicts come from `git merge-tree` before anything runs.
import { computed, ref, watch } from "vue";
import type { Divergence } from "../api";
import { api, errorText } from "../api";
import { ideName } from "../ide";
import DialogShell from "./DialogShell.vue";

const props = defineProps<{
  repo: string;
  mode: "pull" | "update";
  info: Divergence;
  /** Update: the branches it can come from, e.g. origin/main and main. */
  bases?: string[];
}>();
const emit = defineEmits<{ close: []; choose: [how: "merge" | "rebase", other: string] }>();

const d = ref<Divergence>(props.info);
const base = ref(props.info.other);
const loading = ref(false);
const error = ref<string | null>(null);

// Another base for "Update from": compare again.
watch(base, async (b) => {
  if (b === d.value.other) return;
  loading.value = true;
  error.value = null;
  try {
    d.value = await api.updateCheck(props.repo, b);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    loading.value = false;
  }
});

const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;
const title = computed(() =>
  props.mode === "pull" ? `Pull ${d.value.other} into ${d.value.branch}` : `Update ${d.value.branch}`,
);
const summary = computed(() => {
  const x = d.value;
  if (x.behind === 0) return `${x.branch} already has everything from ${x.other}.`;
  const theirs = `${x.other} has ${plural(x.behind, "commit")} that ${x.branch} does not`;
  return x.ahead ? `${theirs}, and ${x.branch} has ${plural(x.ahead, "commit")} of its own.` : `${theirs}.`;
});
</script>

<template>
  <DialogShell :title="title" :error="error" :width="520" @close="emit('close')">
    <label v-if="mode === 'update' && bases?.length" class="field">
      <span class="muted">From</span>
      <select v-model="base" :disabled="loading">
        <option v-for="b in bases" :key="b" :value="b">{{ b }}</option>
      </select>
    </label>
    <p>{{ loading ? "Comparing..." : summary }}</p>
    <div v-if="!loading && d.conflicts.length" class="warning">
      <p>
        Expected conflicts in {{ plural(d.conflicts.length, "file") }}. Either way stops so you can resolve them in
        {{ ideName }}, then Continue (or Abort).
      </p>
      <ul class="files">
        <li v-for="f in d.conflicts" :key="f" class="mono">{{ f }}</li>
      </ul>
    </div>
    <dl v-if="!loading && d.behind" class="choices">
      <dt>Merge</dt>
      <dd>
        Adds a merge commit that brings in {{ d.other }}. Nothing is rewritten.
        <span class="command">git merge {{ mode === "update" ? "--no-ff " : "" }}{{ d.other }}</span>
      </dd>
      <dt>Rebase</dt>
      <dd>
        Replays the {{ plural(d.ahead, "commit") }} of {{ d.branch }} on top of {{ d.other }}, as new commits. If they were
        pushed already, pushing again would need a force push, which this app never does.
        <span class="command">git rebase {{ d.other }}</span>
      </dd>
    </dl>
    <template #note>Undo is available afterwards.</template>
    <template #footer>
      <button @click="emit('close')">Cancel</button>
      <button :disabled="loading || !d.behind" @click="emit('choose', 'rebase', d.other)">Rebase</button>
      <button class="primary" :disabled="loading || !d.behind" @click="emit('choose', 'merge', d.other)">Merge</button>
    </template>
  </DialogShell>
</template>

<style scoped>
.files {
  margin: 0;
  padding-left: 18px;
}

.choices {
  display: grid;
  grid-template-columns: auto 1fr;
  gap: 8px 12px;
  margin: 8px 0 0;
}

.choices dt {
  font-weight: 600;
}

.choices dd {
  margin: 0;
}

.choices .command {
  display: block;
  margin-top: 2px;
}
</style>
