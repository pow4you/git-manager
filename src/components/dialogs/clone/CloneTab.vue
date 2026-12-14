<script setup lang="ts">
// Element: one tab; its text comes in the slot.
defineProps<{ active: boolean }>();
</script>

<template>
  <button type="button" role="tab" class="tab" :class="{ active }" :aria-selected="active"><slot /></button>
</template>

