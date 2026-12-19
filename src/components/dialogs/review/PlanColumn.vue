<script setup lang="ts">
// Box: a column of the board that takes dropped blocks: the uncommitted changes (`OUT`) or a
// commit. Its content comes in the slot. The uncommitted column is pinned at the left so it stays
// in view however many commits there are; its shadow covers the board's padding strip, where
// scrolled columns would show, and deepens once the board is scrolled.
import { cn } from "@/cn";
import { OUT, useReview } from "./review";

defineProps<{ target: number; hint: string }>();
const r = useReview();
</script>

<template>
  <section
    :class="
      cn(
        'column flex-[0_0_22.5rem] flex flex-col gap-5 p-8 overflow-y-auto border border-border rounded-8 bg-bg-subtle transition-[box-shadow] duration-333 ease-[ease]',
        target === OUT && 'out sticky left-0 z-1 basis-[21.25rem] border-dashed shadow-[0.25rem_0_0.75rem_-0.25rem_rgb(0_0_0/0.2)]',
        target === OUT && r.scrolled && 'shadow-[0.25rem_0_0.75rem_-0.25rem_rgb(0_0_0/0.3)]',
      )
    "
    data-accept="plan-unit"
    :data-hint-plan-unit="hint"
    @gm-drop="r.onDrop($event, target)"
  >
    <slot />
  </section>
</template>
