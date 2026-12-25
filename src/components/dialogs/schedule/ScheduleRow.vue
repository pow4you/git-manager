<script setup lang="ts">
// Box: one line of controls in the schedule dialog; a label when `label` is set. It shakes when the
// form is sent with a `problem` in it.
import { ref } from "vue";
import { useFieldShake } from "../shared/formCheck";

const props = defineProps<{ label?: boolean; problem?: string | null | false }>();
const el = ref<HTMLElement | null>(null);
useFieldShake(el, () => props.problem);
</script>

<template>
  <component :is="label ? 'label' : 'div'" ref="el" class="flex items-center gap-8"><slot /></component>
</template>
