<script setup lang="ts">
// Box: a dialog's buttons (slot) on the right, a small note (slot `note`) taking the room left,
// and options (slot `start`) before it. A button with a very long name in it is cut. The dialog may change its padding with a class.
import { useAttrs } from "vue";
import { cn } from "@/cn";

defineOptions({ inheritAttrs: false });
const attrs = useAttrs();
</script>

<template>
  <footer v-bind="{ ...attrs, class: cn('flex items-center gap-8 [&>button]:min-w-0 py-13 px-21 border-t border-border', attrs.class) }">
    <slot name="start" />
    <span class="flex-1 text-12 text-muted"><slot name="note" /></span>
    <slot />
  </footer>
</template>
