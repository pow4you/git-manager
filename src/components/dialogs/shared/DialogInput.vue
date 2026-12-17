<script setup lang="ts">
// Element: a text field of a dialog. `autofocus` focuses it when the dialog opens; `autoselect`
// also selects its text then, and again whenever the text is set from outside (a suggestion).
// `problem` draws its edge red.
import { nextTick, onMounted, ref, watch } from "vue";

const value = defineModel<string>({ required: true });
const props = defineProps<{ autofocus?: boolean; autoselect?: boolean; problem?: boolean }>();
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
  <input ref="el" v-model="value" type="text" class="py-5 px-8 font-[family-name:inherit] text-[length:inherit] leading-[inherit] text-inherit bg-bg border rounded-8 select-text" :class="problem ? 'border-danger' : 'border-border'" :aria-invalid="problem || undefined" />
</template>
