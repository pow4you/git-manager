<script setup lang="ts">
// Box: a rebase, merge or other operation in progress: what it needs, Continue and Abort.
// Red while files are in conflict.
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import AbortButton from "./AbortButton.vue";
import ContinueButton from "./ContinueButton.vue";

const operations = useOperationsStore();
const repo = useRepoStore();
</script>

<template>
  <div v-if="operations.message" class="op-bar" :class="{ conflict: repo.op?.conflicted.length }">
    <span>{{ operations.message }}</span>
    <span class="actions">
      <ContinueButton />
      <AbortButton />
    </span>
  </div>
</template>

<style scoped>
.op-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--s13);
  padding: var(--s8) var(--s13);
  background: var(--badge-local);
  color: var(--badge-local-text);
  border-bottom: 0.0625rem solid var(--border);
}

.op-bar.conflict {
  background: var(--diff-del);
  color: var(--text);
}

.actions {
  display: flex;
  gap: var(--s5);
  flex: none;
}
</style>
