<script setup lang="ts">
// Element: one label and value pair of a <dl> grid; the value is the slot.
defineProps<{ label: string; title?: string }>();
</script>

<template>
  <dt class="text-muted">{{ label }}</dt>
  <dd class="m-0 overflow-hidden text-ellipsis" :title="title"><slot /></dd>
</template>
