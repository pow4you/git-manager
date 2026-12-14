<script setup lang="ts">
// Element: a small muted line under an item's label.
</script>

<template>
  <div class="meta muted"><slot /></div>
</template>

<style scoped>
.meta {
  font-size: var(--fs-sm);
}
</style>
