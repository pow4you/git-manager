<script setup lang="ts">
// Element: a small rounded label at the end of a sidebar row ("2 changes", "local", "missing");
// `tone` picks one of the app's badge colours (style.css), `title` explains it.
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
</style>
