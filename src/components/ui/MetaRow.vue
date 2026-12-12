<script setup lang="ts">
// Element: one label and value pair of a <dl> grid; the value is the slot.
defineProps<{ label: string; title?: string }>();
</script>

<template>
  <dt>{{ label }}</dt>
  <dd :title="title"><slot /></dd>
</template>

<style scoped>
dt {
  color: var(--text-muted);
}

dd {
  margin: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}
</style>
