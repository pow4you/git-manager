<script setup lang="ts">
// Element: a hint under a setting's control; red when the value is not valid.
defineProps<{ error?: boolean }>();
</script>

<template>
  <span class="hint" :class="error ? 'error' : 'muted'"><slot /></span>
</template>

<style scoped>
.hint {
  font-size: 0.75rem;
}

.error {
  color: var(--danger);
}
</style>
