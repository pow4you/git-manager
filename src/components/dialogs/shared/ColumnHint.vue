<script setup lang="ts">
// Element: a small muted note in an empty column.
</script>

<template>
  <p class="hint muted"><slot /></p>
</template>

<style scoped>
.hint {
  margin: 0.125rem;
  font-size: 0.75rem;
}
</style>
