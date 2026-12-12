<script setup lang="ts">
// Element: a small square button holding an icon (the slot); its title is also its label. Clicks
// fall through to the caller.
defineProps<{ title: string; disabled?: boolean }>();
</script>

<template>
  <button class="icon-button" :title="title" :aria-label="title" :disabled="disabled">
    <slot />
  </button>
</template>

<style scoped>
.icon-button {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 1.5rem;
  height: 1.5rem;
  padding: 0;
  border-color: transparent;
  background: transparent;
  color: var(--text-muted);
}

.icon-button:hover:not(:disabled) {
  color: var(--text);
  background: var(--bg-hover);
}
</style>
