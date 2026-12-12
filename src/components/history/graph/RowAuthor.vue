<script setup lang="ts">
// Element: the author column of a graph row.
defineProps<{ author: string }>();
</script>

<template>
  <div class="author muted">{{ author }}</div>
</template>

<style scoped>
.author {
  flex: none;
  width: 8.125rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
