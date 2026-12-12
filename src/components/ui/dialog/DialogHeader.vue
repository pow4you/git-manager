<script setup lang="ts">
// Box: a dialog's title, and what goes under it (slot).
defineProps<{ title: string }>();
</script>

<template>
  <header>
    <h2>{{ title }}</h2>
    <slot />
  </header>
</template>

<style scoped>
/* Spacing is the dialog's to change. */
:where(header) {
  padding: 1rem 1.25rem 0.25rem;
}

:where(h2) {
  margin: 0 0 0.375rem;
}

h2 {
  font-size: 1rem;
  overflow-wrap: anywhere;
}

header :slotted(p) {
  margin: 0;
}
</style>
