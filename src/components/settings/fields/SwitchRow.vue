<script setup lang="ts">
// Element: an on/off switch: what it does and a hint on the left, the switch on the right. A click
// anywhere on the row turns it.
const on = defineModel<boolean>({ required: true });
defineProps<{ label: string; hint?: string }>();
</script>

<template>
  <label class="flex items-center justify-between gap-21 py-8 cursor-pointer">
    <span class="flex flex-col gap-2">
      <span class="font-medium">{{ label }}</span>
      <span v-if="hint" class="text-muted">{{ hint }}</span>
    </span>
    <input
      type="checkbox"
      role="switch"
      :checked="on"
      class="relative flex-none appearance-none m-0 w-34 h-21 rounded-full border border-muted bg-bg-hover cursor-pointer transition-colors duration-111 checked:border-accent checked:bg-accent before:absolute before:top-1/2 before:left-3 before:size-13 before:-translate-y-1/2 before:rounded-full before:bg-muted before:transition-[translate,background-color] before:duration-111 checked:before:translate-x-13 checked:before:bg-accent-contrast motion-reduce:before:transition-none"
      @change="on = ($event.target as HTMLInputElement).checked"
    />
  </label>
</template>
