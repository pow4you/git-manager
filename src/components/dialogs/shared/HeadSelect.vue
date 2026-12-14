<script setup lang="ts">
// Element: a small select inside a dialog's heading sentence ("into [main]").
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
  padding: var(--s2) var(--s5);
  margin: 0 var(--s5);
}
</style>
