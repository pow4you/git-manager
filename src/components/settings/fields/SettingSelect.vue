<script setup lang="ts">
// Element: a select of Settings (ui/Select); the options come in the slot as SelectOption.
import Select from "@/components/ui/Select.vue";

defineOptions({ inheritAttrs: false });
const value = defineModel<string>({ required: true });
</script>

<template>
  <!-- One box, so that the closed list beside the button takes no gap in a row. -->
  <span class="flex min-w-0"><Select v-model="value" v-bind="$attrs" :class="['min-w-[13rem] max-w-full px-8', $attrs.class]"><slot /></Select></span>
</template>
