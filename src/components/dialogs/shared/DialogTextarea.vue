<script setup lang="ts">
// Element: a multi-line text field of a dialog. Its edge is red while its field has a problem.
import { inject } from "vue";
import { FIELD_WRONG } from "./formCheck";

const value = defineModel<string>({ required: true });
const problem = inject(FIELD_WRONG, null);
</script>

<template>
  <textarea v-model="value" class="py-5 px-8 font-[family-name:inherit] text-[length:inherit] leading-[inherit] text-inherit bg-bg border rounded-8 resize-y select-text" :class="problem ? 'border-danger' : 'border-border'" :aria-invalid="problem || undefined" />
</template>
