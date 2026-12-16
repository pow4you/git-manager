<script setup lang="ts">
// Box: a setting: its label on the left, the control (slot) on the right, hints (SettingHint)
// under the control. A <label> unless `div` is set, so a click on the label reaches the control.
withDefaults(defineProps<{ label: string; div?: boolean }>(), { div: false });
</script>

<template>
  <component :is="div ? 'div' : 'label'" class="grid grid-cols-[11.25rem_minmax(0,1fr)] items-center gap-y-5 gap-x-13 my-8 mx-0">
    <span class="text-muted">{{ label }}</span>
    <slot />
  </component>
</template>
