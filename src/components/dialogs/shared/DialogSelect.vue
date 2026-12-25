<script setup lang="ts">
// Element: a select of a dialog (ui/Select); the options come in the slot as SelectOption.
import { inject } from "vue";
import { FIELD_WRONG } from "./formCheck";
import Select from "@/components/ui/Select.vue";

const value = defineModel<string>({ required: true });
const problem = inject(FIELD_WRONG, null);
</script>

<template>
  <Select v-model="value" class="px-8" :class="problem && 'border-danger'" :aria-invalid="problem || undefined"><slot /></Select>
</template>
