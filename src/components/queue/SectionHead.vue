<script setup lang="ts">
// Element: a section's title, with room for an action after it.
</script>

<template>
  <h3><slot /></h3>
</template>

<style scoped>
h3 {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  margin: 0.875rem 0 0.375rem;
  font-size: 0.75rem;
  font-weight: 600;
  color: var(--text-muted);
}
</style>
