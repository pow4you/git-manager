<script setup lang="ts">
// Element: a small text button on the board; its text comes in the slot.
</script>

<template>
  <button class="mini"><slot /></button>
</template>

<style scoped>
.mini {
  padding: 0 var(--s5);
  font-size: var(--fs-xs);
}
</style>
