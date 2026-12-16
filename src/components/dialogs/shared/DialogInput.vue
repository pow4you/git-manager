<script setup lang="ts">
// Element: a text field of a dialog. `autofocus` focuses it when the dialog opens; `autoselect`
// also selects its text then, and again whenever the text is set from outside (a suggestion).
import { nextTick, onMounted, ref, watch } from "vue";

const value = defineModel<string>({ required: true });
const props = defineProps<{ autofocus?: boolean; autoselect?: boolean }>();
const el = ref<HTMLInputElement | null>(null);

onMounted(() => {
  if (props.autofocus || props.autoselect) el.value?.focus();
  if (props.autoselect) el.value?.select();
});
watch(value, (v) => {
  if (props.autoselect && el.value && el.value.value !== v) void nextTick(() => el.value?.select());
});
</script>

<template>
  <input ref="el" v-model="value" type="text" />
</template>

<style scoped>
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
