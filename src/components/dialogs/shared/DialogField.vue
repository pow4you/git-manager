<script setup lang="ts">
// Box: a labelled field of a dialog: the label above, the control (slot) under it. Spaced from
// what follows unless the dialog sets another margin. `problem` says in red what is wrong with it;
// the control gets a red edge, and shakes when the form is sent like that (formCheck).
import { computed, provide, ref, useAttrs } from "vue";
import { cn } from "@/cn";
import FieldHint from "./FieldHint.vue";
import { FIELD_WRONG, useFieldShake } from "./formCheck";

defineOptions({ inheritAttrs: false });
const props = defineProps<{ label?: string; problem?: string | null | false }>();
const attrs = useAttrs();

const el = ref<HTMLElement | null>(null);
provide(FIELD_WRONG, computed(() => !!props.problem));
useFieldShake(el, () => props.problem);
</script>

<template>
  <label ref="el" v-bind="{ ...attrs, class: cn('flex flex-col gap-5 mb-8', attrs.class) }">
    <span v-if="label" class="text-muted">{{ label }}</span>
    <slot />
    <FieldHint v-if="problem" problem role="alert">{{ problem }}</FieldHint>
  </label>
</template>
