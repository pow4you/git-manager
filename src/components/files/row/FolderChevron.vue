<script setup lang="ts">
// Element: points right while the folder is folded, down while it is open.
import { ChevronRightIcon } from "lucide-vue-next";

defineProps<{ open: boolean }>();
</script>

<template>
  <ChevronRightIcon class="chevron" :class="{ expanded: open }" :size="14" aria-hidden="true" />
</template>

<style scoped>
.chevron {
  flex: none;
  color: var(--text-muted);
  transition: transform var(--dur-fast) var(--ease-out);
}

.chevron.expanded {
  transform: rotate(90deg);
}
</style>
