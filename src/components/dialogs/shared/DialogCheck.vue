<script setup lang="ts">
// Element: a checkbox of a dialog with its text (slot).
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
  display: flex;
  align-items: center;
  gap: var(--s5);
}
</style>
