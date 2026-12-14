<script setup lang="ts">
// Element: the small count on Pull and Push (commits to pull or push, or "new").
</script>

<template>
  <span class="count"><slot /></span>
</template>

<style scoped>
.count {
  margin-left: var(--s5);
  font-size: var(--fs-xs);
  font-variant-numeric: tabular-nums;
  /* Muted by opacity, so it reads on Push's accent fill too. */
  color: inherit;
  opacity: 0.7;
}
</style>
