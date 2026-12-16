<script setup lang="ts">
// Element: the dot in front of what is checked out here: the current branch, the open worktree.
</script>

<template>
  <span class="head-dot" aria-hidden="true" />
</template>

<style scoped>
.head-dot {
  position: absolute;
  left: var(--s3);
  top: 50%;
  width: 0.375rem;
  height: 0.375rem;
  margin-top: -0.1875rem;
  border-radius: 50%;
  background: var(--accent);
}
</style>
