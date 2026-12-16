<script setup lang="ts">
// Element: why the steps cannot be applied as they are.
import { useReshape } from "./reshape";

const r = useReshape();
</script>

<template>
  <ul v-if="r.problems.length" class="problems">
    <li v-for="p in r.problems" :key="p">{{ p }}</li>
  </ul>
</template>

<style scoped>
.problems {
  margin: var(--s8) 0 0;
  padding-left: var(--s21);
  color: var(--danger);
}
</style>
