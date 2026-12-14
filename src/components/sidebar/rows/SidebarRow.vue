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
  gap: var(--s5);
  padding: var(--s3) var(--s13) var(--s3) calc(var(--s21) + var(--depth, 0) * var(--s13));
  cursor: default;
}

.branch:hover {
  background: var(--bg-hover);
}
</style>
