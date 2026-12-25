<script setup lang="ts">
// Box: a setting in a SettingsGroup: its label and a short hint on the left (red when the value is
// not valid), the control (slot) on the right, or below when `stacked` or where
// the group is too narrow for both. A <label> unless `div` is
// set, so a click on the label reaches the control. Slot `badge`: beside the label.
defineProps<{ label: string; hint?: string; error?: boolean; div?: boolean; stacked?: boolean }>();
</script>

<template>
  <component :is="div || stacked ? 'div' : 'label'" class="flex gap-x-21 gap-y-8 py-8" :class="stacked ? 'flex-col' : 'items-center justify-between @max-[30em]/group:flex-col @max-[30em]/group:items-stretch'">
    <span class="flex flex-col gap-2 min-w-0">
      <span class="flex flex-wrap items-center gap-x-8 font-medium">{{ label }}<slot name="badge" /></span>
      <span v-if="hint" class="[overflow-wrap:anywhere]" :class="error ? 'text-danger' : 'text-muted'">{{ hint }}</span>
    </span>
    <span class="flex items-center gap-8" :class="stacked ? 'flex-wrap' : 'flex-none max-w-[60%] @max-[30em]/group:max-w-full @max-[30em]/group:flex-wrap'"><slot /></span>
  </component>
</template>
