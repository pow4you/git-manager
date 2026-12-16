<script setup lang="ts">
// Element: a small note under a setting; red for a problem.
defineProps<{ error?: boolean }>();
</script>

<template>
  <p class="text-12" :class="error ? 'text-danger' : 'text-muted'"><slot /></p>
</template>
