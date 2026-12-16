<script setup lang="ts">
// Element: a labelled text field of an Accounts form. Attributes (type, placeholder, disabled...)
// go to the input.
defineOptions({ inheritAttrs: false });
const value = defineModel<string>({ required: true });
defineProps<{ label: string }>();
</script>

<template>
  <label class="grid grid-cols-[8.75rem_1fr] items-center gap-8">
    {{ label }}
    <input v-model="value" class="py-5 px-8 select-text font-[family-name:inherit] text-[length:inherit] leading-[inherit] text-inherit bg-bg border border-border rounded-8" v-bind="$attrs" />
  </label>
</template>
