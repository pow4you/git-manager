<script setup lang="ts">
// Box: the commits, oldest first, in their new order.
import { useReshape } from "./reshape";
import StepItem from "./StepItem.vue";

const r = useReshape();
</script>

<template>
  <ol class="rows">
    <StepItem v-for="(row, i) in r.rows" :key="row.hash" :row="row" :index="i" />
  </ol>
</template>

<style scoped>
.rows {
  list-style: none;
  margin: 0;
  padding: 0;
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
}
</style>
