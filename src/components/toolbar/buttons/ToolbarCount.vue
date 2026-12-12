<script setup lang="ts">
// Element: the small count on Pull and Push (commits to pull or push, or "new").
</script>

<template>
  <span class="count"><slot /></span>
</template>

<style scoped>
.count {
  margin-left: 0.3125rem;
  font-size: 0.6875rem;
  font-variant-numeric: tabular-nums;
  color: var(--text-muted);
}
</style>
