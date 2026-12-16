<script setup lang="ts">
// Element: the short commit id column of a graph row.
defineProps<{ hash: string }>();
</script>

<template>
  <div class="sha muted">{{ hash.slice(0, 7) }}</div>
</template>

<style scoped>
.sha {
  flex: none;
  width: var(--col-sha);
  padding: 0 var(--s8);
  overflow: hidden;
  font-family: var(--mono);
  font-size: var(--fs-sm);
  white-space: nowrap;
}
</style>
