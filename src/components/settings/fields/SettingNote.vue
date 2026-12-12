<script setup lang="ts">
// Element: a small note under a setting; red for a problem.
defineProps<{ error?: boolean }>();
</script>

<template>
  <p :class="error ? 'error' : 'muted'"><slot /></p>
</template>

<style scoped>
p {
  font-size: 0.75rem;
}

.error {
  color: var(--danger);
}
</style>
