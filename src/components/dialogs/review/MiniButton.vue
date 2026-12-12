<script setup lang="ts">
// Element: a small text button on the board; its text comes in the slot.
</script>

<template>
  <button class="mini"><slot /></button>
</template>

<style scoped>
.mini {
  padding: 0 0.375rem;
  font-size: 0.6875rem;
}
</style>
