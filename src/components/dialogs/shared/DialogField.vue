<script setup lang="ts">
// Box: a labelled field of a dialog: the label above, the control (slot) under it. Spaced from
// what follows unless the dialog sets another margin.
import { useAttrs } from "vue";
import { cn } from "@/cn";

defineOptions({ inheritAttrs: false });
defineProps<{ label: string }>();
const attrs = useAttrs();
</script>

<template>
  <label v-bind="{ ...attrs, class: cn('flex flex-col gap-5 mb-8', attrs.class) }">
    <span class="text-muted">{{ label }}</span>
    <slot />
  </label>
</template>
