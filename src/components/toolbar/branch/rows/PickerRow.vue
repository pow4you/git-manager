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
  gap: 0.375rem;
  min-height: 1.625rem;
  padding: 0.125rem 0.375rem 0.125rem calc(0.5rem + var(--depth, 0) * 0.875rem);
  border-radius: 0.25rem;
  cursor: default;
}

.row.active {
  background: var(--bg-hover);
}
</style>
