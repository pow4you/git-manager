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
  gap: 0.25rem;
}

/* Spacing is the dialog's to change. */
:where(.field) {
  margin-bottom: 0.625rem;
}
</style>
