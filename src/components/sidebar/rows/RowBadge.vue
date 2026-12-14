<script setup lang="ts">
// Element: a small rounded label at the end of a sidebar row ("2 changes", "local only",
// "missing"); `tone` picks its colours, `title` explains it.
withDefaults(defineProps<{ tone?: "muted" | "tag" | "local" | "remote" | "warn"; title?: string }>(), {
  tone: "muted",
  title: undefined,
});
</script>

<template>
  <span class="badge row-badge" :class="tone" :title="title"><slot /></span>
</template>

<style scoped>
.row-badge {
  flex: none;
}

.muted {
  background: var(--bg-hover);
  color: var(--text-muted);
}

.warn {
  background: var(--diff-del);
  color: var(--text);
}
</style>
