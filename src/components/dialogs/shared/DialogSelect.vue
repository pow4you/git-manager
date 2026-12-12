<script setup lang="ts">
// Element: a select of a dialog; the options come in the slot.
const value = defineModel<string>();
</script>

<template>
  <select v-model="value"><slot /></select>
</template>

<style scoped>
select {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.3125rem 0.5rem;
  user-select: text;
}
</style>
