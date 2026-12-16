<script setup lang="ts">
// Element: a labelled text field of an Accounts form. Attributes (type, placeholder, disabled...)
// go to the input.
defineOptions({ inheritAttrs: false });
const value = defineModel<string>({ required: true });
defineProps<{ label: string }>();
</script>

<template>
  <label>
    {{ label }}
    <input v-model="value" v-bind="$attrs" />
  </label>
</template>

<style scoped>
label {
  display: grid;
  grid-template-columns: 8.75rem 1fr;
  align-items: center;
  gap: var(--s8);
}

input {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: var(--s5) var(--s8);
  user-select: text;
}
</style>
