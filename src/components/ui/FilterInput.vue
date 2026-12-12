<script setup lang="ts">
// Element: a text field for narrowing a list, focused when it appears.
import { onMounted, ref } from "vue";

defineProps<{ placeholder: string }>();
const value = defineModel<string>({ required: true });
const input = ref<HTMLInputElement | null>(null);
onMounted(() => input.value?.focus());
</script>

<template>
  <input ref="input" v-model="value" :placeholder="placeholder" spellcheck="false" />
</template>
