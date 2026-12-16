<script setup lang="ts">
// Element: an option of what happens around the new branches, explained in its tooltip.
const checked = defineModel<boolean>({ required: true });
defineProps<{ disabled?: boolean }>();
</script>

<template>
  <label class="delete">
    <input v-model="checked" type="checkbox" :disabled="disabled" />
    <slot />
  </label>
</template>

<style scoped>
.delete {
  display: flex;
  align-items: center;
  gap: var(--s5);
}
</style>
