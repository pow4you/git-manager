<script setup lang="ts">
// Box: a labelled field of a dialog: the label above, the control (slot) under it.
defineProps<{ label: string }>();
</script>

<template>
  <label class="field">
    <span class="muted">{{ label }}</span>
    <slot />
  </label>
</template>

<style scoped>
.field {
  display: flex;
  flex-direction: column;
  gap: var(--s5);
}

/* Spacing is the dialog's to change. */
:where(.field) {
  margin-bottom: var(--s8);
}
</style>
