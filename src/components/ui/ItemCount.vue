<script setup lang="ts">
// Element: a small muted number beside a name: how many things a folder, group or folded parent
// holds.
defineProps<{ count: number }>();
</script>

<template>
  <span class="item-count">{{ count }}</span>
</template>

<style scoped>
.item-count {
  flex: none;
  font-size: var(--fs-xs);
  font-weight: 400;
  color: var(--text-muted);
  font-variant-numeric: tabular-nums;
}
</style>
