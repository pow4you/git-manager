<script setup lang="ts">
// Element: a checkbox of a dialog with its text (slot).
const checked = defineModel<boolean>({ required: true });
defineProps<{ disabled?: boolean }>();
</script>

<template>
  <label class="check flex items-center gap-5">
    <input v-model="checked" type="checkbox" :disabled="disabled" />
    <slot />
  </label>
</template>
