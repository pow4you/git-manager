<script setup lang="ts">
// Element: a small number or date field inside a line of text and choices ("Last [50] commits").
const value = defineModel<string | number>({ required: true });
defineProps<{ type: "number" | "date"; min?: number; disabled?: boolean }>();
</script>

<template>
  <input v-if="type === 'number'" v-model.number="value" type="number" :min="min" :disabled="disabled" class="w-55 py-2 px-5 font-[family-name:inherit] text-[length:inherit] leading-[inherit] text-inherit bg-bg border border-border rounded-8" />
  <input v-else v-model="value" type="date" :disabled="disabled" class="py-2 px-5 font-[family-name:inherit] text-[length:inherit] leading-[inherit] text-inherit bg-bg border border-border rounded-8" />
</template>
