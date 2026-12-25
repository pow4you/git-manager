<script setup lang="ts">
// Element: a setting that is on or off: a SettingRow with a switch. A click anywhere on the row turns
// it. Slots: `badge` beside the label, and what comes before the switch.
import SettingRow from "./SettingRow.vue";

const on = defineModel<boolean>({ required: true });
defineProps<{ label: string; hint?: string; disabled?: boolean }>();
</script>

<template>
  <SettingRow :label="label" :hint="hint" :class="disabled ? 'opacity-50' : 'cursor-pointer'">
    <template #badge><slot name="badge" /></template>
    <slot />
    <input
      type="checkbox"
      role="switch"
      :checked="on"
      :disabled="disabled"
      class="relative flex-none appearance-none m-0 w-34 h-21 rounded-full border border-muted bg-bg-hover cursor-pointer disabled:cursor-default transition-colors duration-111 checked:border-accent checked:bg-accent before:absolute before:top-1/2 before:left-3 before:size-13 before:-translate-y-1/2 before:rounded-full before:bg-muted before:transition-[translate,background-color] before:duration-111 checked:before:translate-x-13 checked:before:bg-accent-contrast motion-reduce:before:transition-none"
      @change="on = ($event.target as HTMLInputElement).checked"
    />
  </SettingRow>
</template>
