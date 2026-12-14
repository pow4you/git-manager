<script setup lang="ts">
// Element: a small muted note in an empty column.
</script>

<template>
  <p class="hint muted"><slot /></p>
</template>

<style scoped>
.hint {
  margin: var(--s2);
  font-size: var(--fs-sm);
}
</style>
