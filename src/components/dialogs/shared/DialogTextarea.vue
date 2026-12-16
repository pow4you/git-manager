<script setup lang="ts">
// Element: a multi-line text field of a dialog.
const value = defineModel<string>({ required: true });
</script>

<template>
  <textarea v-model="value" class="py-5 px-8 font-[family-name:inherit] text-[length:inherit] leading-[inherit] text-inherit bg-bg border border-border rounded-8 resize-y select-text" />
</template>
