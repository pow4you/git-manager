<script setup lang="ts">
// Element: the chevron of anything that folds (a folder, a parent branch, a group, a merge); points
// right while folded and down while open. Every tree and fold in the app draws this one.
import { ChevronRightIcon } from "lucide-vue-next";

defineProps<{ open: boolean }>();
</script>

<template>
  <span class="fold inline-flex shrink-0 items-center justify-center size-fold text-muted" aria-hidden="true"
    ><ChevronRightIcon class="transition-transform" :class="{ 'rotate-90': open }" :size="14"
  /></span>
</template>
