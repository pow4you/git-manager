<script setup lang="ts">
// Element: a multi-line text field of a dialog.
const value = defineModel<string>({ required: true });
</script>

<template>
  <textarea v-model="value" />
</template>

<style scoped>
textarea {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.3125rem 0.5rem;
  resize: vertical;
  user-select: text;
}
</style>
