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
  gap: var(--s5) var(--s13);
  padding: var(--s8) var(--s21);
  border-top: 0.0625rem solid var(--border);
}
</style>
