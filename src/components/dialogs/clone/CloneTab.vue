<script setup lang="ts">
// Element: one tab; its text comes in the slot.
defineProps<{ active: boolean }>();
</script>

<template>
  <button type="button" role="tab" :class="{ active }"><slot /></button>
</template>

<style scoped>
.active {
  background: var(--bg-hover);
  font-weight: 600;
}
</style>
