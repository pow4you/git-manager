<script setup lang="ts">
// Box: a dialog's title, and what goes under it (slot). The title names the dialog for screen
// readers (Reka's DialogTitle), so it sits inside a DialogFrame.
import { DialogTitle } from "reka-ui";

defineProps<{ title: string }>();
</script>

<template>
  <header>
    <DialogTitle as="h2">{{ title }}</DialogTitle>
    <slot />
  </header>
</template>

<style scoped>
/* Spacing is the dialog's to change. */
:where(header) {
  padding: var(--s13) var(--s21) var(--s5);
}

:where(h2) {
  margin: 0 0 var(--s5);
}

h2 {
  font-size: var(--fs-lg);
  line-height: 1.25;
  overflow-wrap: anywhere;
}

header :slotted(p) {
  margin: 0;
}
</style>
