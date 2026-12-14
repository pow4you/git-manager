<script setup lang="ts">
// Element: a line number, or blank where the line does not exist on that side.
defineProps<{ n: number | null | undefined }>();
</script>

<template>
  <span class="no">{{ n ?? "" }}</span>
</template>

<style scoped>
.no {
  padding-right: var(--s5);
  text-align: right;
  color: var(--text-muted);
  user-select: none;
}
</style>
