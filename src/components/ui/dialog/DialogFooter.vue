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
  gap: var(--s8);
  padding: var(--s13) var(--s21);
  border-top: 0.0625rem solid var(--border);
}

.note {
  flex: 1;
  font-size: var(--fs-sm);
}
</style>
