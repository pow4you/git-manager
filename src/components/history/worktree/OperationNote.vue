<script setup lang="ts">
// Element: what a rebase, merge or other operation in progress needs; nothing otherwise.
import { useOperationsStore } from "@/stores/operations";

const operations = useOperationsStore();
</script>

<template>
  <p v-if="operations.message" class="op">{{ operations.message }}</p>
</template>

<style scoped>
.op {
  padding: 0.375rem 0.5rem;
  border-radius: var(--radius);
  background: var(--bg-subtle);
}
</style>
