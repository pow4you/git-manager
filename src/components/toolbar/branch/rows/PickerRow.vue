<script setup lang="ts">
// Box: one line of the branch picker, indented by its depth, tinted while highlighted. Clicks and
// mouse moves fall through to the list.
defineProps<{ depth?: number; active?: boolean }>();
</script>

<template>
  <div class="row" :class="{ active }" :style="{ '--depth': depth ?? 0 }" role="option" :aria-selected="active">
    <slot />
  </div>
</template>

<style scoped>
.row {
  display: flex;
  align-items: center;
  gap: var(--s5);
  min-height: var(--row-height);
  padding: var(--s2) var(--s5) var(--s2) calc(var(--s8) + var(--depth, 0) * var(--s13));
  border-radius: 0.25rem;
  cursor: default;
}

.row.active {
  background: var(--bg-hover);
}
</style>
