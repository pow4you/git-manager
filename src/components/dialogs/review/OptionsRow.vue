<script setup lang="ts">
// Box: a row of settings for the whole plan, above the buttons.
</script>

<template>
  <div class="options"><slot /></div>
</template>

<style scoped>
.options {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.375rem 1rem;
  padding: 0.5rem 1.25rem;
  border-top: 0.0625rem solid var(--border);
}
</style>
