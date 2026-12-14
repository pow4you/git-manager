<script setup lang="ts">
// Box: a setting: its label on the left, the control (slot) on the right, hints (SettingHint)
// under the control. A <label> unless `div` is set, so a click on the label reaches the control.
withDefaults(defineProps<{ label: string; div?: boolean }>(), { div: false });
</script>

<template>
  <component :is="div ? 'div' : 'label'" class="row">
    <span class="label">{{ label }}</span>
    <slot />
  </component>
</template>

<style scoped>
.row {
  display: grid;
  grid-template-columns: 11.25rem minmax(0, 1fr);
  align-items: center;
  gap: var(--s5) var(--s13);
  margin: var(--s8) 0;
}

.row :slotted(.hint) {
  grid-column: 2;
}

.label {
  color: var(--text-muted);
}
</style>
