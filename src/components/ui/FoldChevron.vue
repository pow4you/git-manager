<script setup lang="ts">
// Element: the chevron of a folder row; points down while open.
import { ChevronRightIcon } from "lucide-vue-next";

defineProps<{ open: boolean }>();
</script>

<template>
  <span class="fold" :class="{ open }" aria-hidden="true"><ChevronRightIcon :size="12" /></span>
</template>

<style scoped>
.fold {
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 0.875rem;
  height: 0.875rem;
  margin-right: calc(var(--s2) * -1);
  color: var(--text-muted);
}

.fold svg {
  transition: transform 0.12s ease;
}

.fold.open svg {
  transform: rotate(90deg);
}
</style>
