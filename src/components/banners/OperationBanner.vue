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
  <div
    v-if="operations.message"
    class="flex items-center justify-between gap-13 py-8 px-13 border-b border-border"
    :class="repo.op?.conflicted.length ? 'bg-diff-del text-fg' : 'bg-badge-local text-badge-local-text'"
  >
    <span>{{ operations.message }}</span>
    <span class="flex shrink-0 gap-5">
      <ContinueButton />
      <AbortButton />
    </span>
  </div>
</template>
