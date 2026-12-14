<script setup lang="ts">
// Element: lines in a small scrolling box under the question, such as the changes that removing a
// worktree would throw away.
defineProps<{ lines: string[] }>();
</script>

<template>
  <pre class="lines">{{ lines.join("\n") }}</pre>
</template>

<style scoped>
.lines {
  max-height: 10rem;
  overflow: auto;
  margin: 0 0 var(--s8);
  padding: var(--s5) var(--s8);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  font-family: var(--mono);
  font-size: var(--fs-xs);
  white-space: pre;
}
</style>
