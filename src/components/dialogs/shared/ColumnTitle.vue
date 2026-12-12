<script setup lang="ts">
// Element: the small muted title of a board column.
</script>

<template>
  <h3><slot /></h3>
</template>

<style scoped>
h3 {
  margin: 0.125rem 0.125rem 0.25rem;
  font-size: 0.75rem;
  font-weight: 600;
  color: var(--text-muted);
}
</style>
