<script setup lang="ts">
// Element: a warning on a red background; its content comes in the slot.
</script>

<template>
  <div class="warning"><slot /></div>
</template>

<style scoped>
:where(.warning) {
  margin: 0 0 var(--s8);
}

.warning {
  padding: var(--s8) var(--s13);
  border-radius: var(--radius);
  background: var(--diff-del);
}

.warning :slotted(p) {
  margin: 0 0 var(--s8);
}

.warning :slotted(p:last-child) {
  margin: 0;
}
</style>
