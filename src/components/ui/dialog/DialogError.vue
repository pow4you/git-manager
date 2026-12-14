<script setup lang="ts">
// Element: what went wrong in a dialog, above its buttons.
defineProps<{ error?: string | null }>();
</script>

<template>
  <p v-if="error" class="error">{{ error }}</p>
</template>

<style scoped>
.error {
  color: var(--danger);
  margin: 0;
  padding: 0 var(--s21) var(--s8);
  white-space: pre-wrap;
  user-select: text;
}
</style>
