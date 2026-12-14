<script setup lang="ts">
// Element: a small note under a setting; red for a problem.
defineProps<{ error?: boolean }>();
</script>

<template>
  <p :class="error ? 'error' : 'muted'"><slot /></p>
</template>

<style scoped>
p {
  font-size: var(--fs-sm);
}

.error {
  color: var(--danger);
}
</style>
