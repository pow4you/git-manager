<script setup lang="ts">
// Element: a checkbox with its text, for the options of the whole plan.
const checked = defineModel<boolean>({ required: true });
defineProps<{ disabled?: boolean }>();
</script>

<template>
  <label class="check">
    <input v-model="checked" type="checkbox" :disabled="disabled" />
    <slot />
  </label>
</template>

<style scoped>
.check {
  display: inline-flex;
  align-items: center;
  gap: 0.3125rem;
}
</style>
