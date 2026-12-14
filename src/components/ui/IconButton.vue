<script setup lang="ts">
// Element: a small square button holding an icon (the slot); its title is also its label. Clicks
// fall through to the caller.
defineProps<{ title: string; disabled?: boolean }>();
</script>

<template>
  <button class="icon-button quiet icon" :title="title" :aria-label="title" :disabled="disabled">
    <slot />
  </button>
</template>

<style scoped>
/* The app's .quiet .icon button, small and muted, for rows and headers. */
.icon-button {
  width: 1.5rem;
  height: 1.5rem;
  color: var(--text-muted);
}

.icon-button:hover:not(:disabled) {
  color: var(--text);
}
</style>
