<script setup lang="ts">
// Element: a select of Settings; the options come in the slot.
</script>

<template>
  <select><slot /></select>
</template>

<style scoped>
select {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: var(--s5) var(--s8);
  user-select: text;
  min-width: 16.25rem;
}
</style>
