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
  gap: var(--s8);
  margin: var(--s13) 0 var(--s5);
  font-size: var(--fs-sm);
  font-weight: 600;
  color: var(--text-muted);
}
</style>
