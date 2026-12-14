<script setup lang="ts">
// Element: a checkbox with its text (slot).
const checked = defineModel<boolean>({ required: true });
defineProps<{ disabled?: boolean }>();
</script>

<template>
  <label class="row">
    <input
      type="checkbox"
      :checked="checked"
      :disabled="disabled"
      @change="checked = ($event.target as HTMLInputElement).checked"
    />
    <span><slot /></span>
  </label>
</template>

<style scoped>
.row {
  display: flex;
  align-items: center;
  gap: var(--s8);
  margin: var(--s8) 0;
}
</style>
