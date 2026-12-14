<script setup lang="ts">
// Element: the header of a group (Recent, Local, a remote, Tags): a click folds it.
import FoldChevron from "@/components/ui/FoldChevron.vue";

defineProps<{ label: string; count: number; open: boolean }>();
</script>

<template>
  <div class="group" role="button" :aria-expanded="open">
    <FoldChevron :open="open" />
    <span class="label">{{ label }}</span>
    <span class="count">{{ count }}</span>
  </div>
</template>

<style scoped>
.group {
  display: flex;
  align-items: center;
  gap: var(--s5);
  margin-top: var(--s5);
  padding: var(--s5) var(--s8) var(--s2) var(--s5);
  font-size: var(--fs-xs);
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  color: var(--text-muted);
  cursor: default;
}

.group:hover {
  color: var(--text);
}

.count {
  font-weight: 400;
  font-variant-numeric: tabular-nums;
}
</style>
