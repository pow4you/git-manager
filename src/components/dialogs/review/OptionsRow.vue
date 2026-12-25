<script setup lang="ts">
// Box: a row of settings for the whole plan, above the buttons. It shakes when the
// form is sent with a `problem` in it.
import { ref } from "vue";
import { useFieldShake } from "../shared/formCheck";

const props = defineProps<{ problem?: string | null | false }>();
const el = ref<HTMLElement | null>(null);
useFieldShake(el, () => props.problem);
</script>

<template>
  <div ref="el" class="flex flex-wrap items-center gap-y-5 gap-x-13 py-8 px-21 border-t border-border"><slot /></div>
</template>
