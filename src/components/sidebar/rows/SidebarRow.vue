<script setup lang="ts">
// Box: one line of the sidebar list, indented by its depth. Handlers and classes fall through.
defineProps<{ depth?: number }>();
</script>

<template>
  <div class="branch" :style="{ '--depth': depth ?? 0 }"><slot /></div>
</template>

<style scoped>
.branch {
  display: flex;
  align-items: center;
  gap: 0.375rem;
  padding: 0.1875rem 0.875rem 0.1875rem calc(1.375rem + var(--depth, 0) * 0.875rem);
  cursor: default;
}

.branch:hover {
  background: var(--bg-hover);
}
</style>
