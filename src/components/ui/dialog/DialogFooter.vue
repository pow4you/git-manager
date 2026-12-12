<script setup lang="ts">
// Box: a dialog's buttons (slot) on the right, a small note (slot `note`) taking the room left,
// and options (slot `start`) before it.
</script>

<template>
  <footer>
    <slot name="start" />
    <span class="note muted"><slot name="note" /></span>
    <slot />
  </footer>
</template>

<style scoped>
footer {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.75rem 1.25rem;
  border-top: 0.0625rem solid var(--border);
}

.note {
  flex: 1;
  font-size: 0.75rem;
}
</style>
