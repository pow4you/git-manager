<script setup lang="ts">
// Element: a warning on a red background; its content comes in the slot.
</script>

<template>
  <div class="warning"><slot /></div>
</template>

<style scoped>
:where(.warning) {
  margin: 0 0 0.5rem;
}

.warning {
  padding: 0.5rem 0.75rem;
  border-radius: var(--radius);
  background: var(--diff-del);
}

.warning :slotted(p) {
  margin: 0 0 0.5rem;
}

.warning :slotted(p:last-child) {
  margin: 0;
}
</style>
