<script setup lang="ts">
// Element: the small muted title of a board column.
</script>

<template>
  <h3><slot /></h3>
</template>

<style scoped>
h3 {
  margin: var(--s2) var(--s2) var(--s5);
  font-size: var(--fs-sm);
  font-weight: 600;
  color: var(--text-muted);
}
</style>
