<script setup lang="ts">
// Element: the chevron of anything that folds (a folder, a parent branch, a group, a merge); points
// right while folded and down while open. Every tree and fold in the app draws this one.
import { ChevronRightIcon } from "lucide-vue-next";

defineProps<{ open: boolean }>();
</script>

<template>
  <span class="fold" :class="{ open }" aria-hidden="true"><ChevronRightIcon :size="14" /></span>
</template>

<style scoped>
.fold {
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: var(--fold);
  height: var(--fold);
  color: var(--text-muted);
}

.fold svg {
  transition: transform var(--dur-fast) var(--ease-out);
}

.fold.open svg {
  transform: rotate(90deg);
}
</style>
