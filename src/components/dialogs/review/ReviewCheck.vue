<script setup lang="ts">
// Element: a checkbox with its text, for the options of the whole plan.
const checked = defineModel<boolean>({ required: true });
defineProps<{ disabled?: boolean }>();
</script>

<template>
  <label class="inline-flex items-center gap-5">
    <input v-model="checked" type="checkbox" :disabled="disabled" />
    <slot />
  </label>
</template>
