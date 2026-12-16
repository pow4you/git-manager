<script setup lang="ts">
// Element: a small select inside a dialog's heading sentence ("into [main]"), as ui/Select; the
// options come in the slot as SelectOption.
import Select from "@/components/ui/Select.vue";

const value = defineModel<string>({ required: true });
</script>

<template>
  <Select v-model="value" class="py-2 px-5 mx-5"><slot /></Select>
</template>
