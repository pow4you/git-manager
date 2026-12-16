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
  padding: var(--s5) var(--s8);
  user-select: text;
}
</style>
