<script setup lang="ts">
// Element: the git commands the merge runs, on one line; the tooltip has all of it.
import { useMerge } from "./merge";

const m = useMerge();
</script>

<template>
  <p class="command mono muted" :title="m.command">{{ m.command }}</p>
</template>

<style scoped>
.command {
  margin: var(--s8) 0 0;
  font-size: var(--fs-sm);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
