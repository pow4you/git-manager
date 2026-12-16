<script setup lang="ts">
// Element: a checkbox with its text (slot).
const checked = defineModel<boolean>({ required: true });
defineProps<{ disabled?: boolean }>();
</script>

<template>
  <label class="flex items-center gap-8 my-8 mx-0">
    <input
      type="checkbox"
      :checked="checked"
      :disabled="disabled"
      @change="checked = ($event.target as HTMLInputElement).checked"
    />
    <span><slot /></span>
  </label>
</template>
