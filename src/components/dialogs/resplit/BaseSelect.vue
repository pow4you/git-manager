<script setup lang="ts">
// Element: the branch the new branches start from; changing it loads the board again.
import { useResplit } from "./resplit";

const r = useResplit();
</script>

<template>
  <select :value="r.baseRef ?? ''" :disabled="r.busy || r.loading" @change="r.load(($event.target as HTMLSelectElement).value)">
    <option v-for="b in r.baseOptions" :key="b" :value="b">{{ r.baseLabel(b) }}</option>
  </select>
</template>

<style scoped>
select {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.0625rem var(--s5);
}
</style>
