<script setup lang="ts">
// Element: a warning on a red background; its content comes in the slot. Spaced from what follows
// unless the dialog sets another margin; paragraphs in it are spaced, the last one not.
import { useAttrs } from "vue";
import { cn } from "@/cn";

defineOptions({ inheritAttrs: false });
const attrs = useAttrs();
const BASE =
  "warning mb-8 py-8 px-13 rounded-8 bg-diff-del [:where(&)_p]:mt-0 [:where(&)_p]:mx-0 [:where(&)_p]:mb-8 [:where(&)_p:last-child]:mb-0";
</script>

<template>
  <div v-bind="{ ...attrs, class: cn(BASE, attrs.class) }"><slot /></div>
</template>
