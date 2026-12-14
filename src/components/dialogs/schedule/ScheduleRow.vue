<script setup lang="ts">
// Box: one line of controls in the schedule dialog; a label when `label` is set.
defineProps<{ label?: boolean }>();
</script>

<template>
  <component :is="label ? 'label' : 'div'" class="row"><slot /></component>
</template>

<style scoped>
.row {
  display: flex;
  align-items: center;
  gap: var(--s8);
}

.row > :slotted(span) {
  min-width: 2.5rem;
}
</style>
