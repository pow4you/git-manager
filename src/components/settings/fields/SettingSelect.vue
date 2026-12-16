<script setup lang="ts">
// Element: a select of Settings (ui/Select); the options come in the slot as SelectOption.
import Select from "@/components/ui/Select.vue";

const value = defineModel<string>({ required: true });
</script>

<template>
  <Select v-model="value" class="justify-self-start min-w-[16.25rem] px-8"><slot /></Select>
</template>
