<script setup lang="ts">
// Box: one row of any tree (files, the branch sidebar, the branch picker): the indent with its
// guides, the fold column, then the slot. `open` set draws the chevron; unset leaves the column
// empty so leaves line up with folders; `flat` drops the column. The `fold` slot replaces the
// chevron, e.g. with a button. Handlers and attributes fall through; a class from the box wins over
// the row's own of the same kind (its insets, say).
import { useAttrs } from "vue";
import { cn } from "@/cn";
import FoldChevron from "./FoldChevron.vue";
import TreeIndent from "./TreeIndent.vue";

defineOptions({ inheritAttrs: false });
withDefaults(
  defineProps<{
    depth?: number;
    lit?: readonly boolean[];
    open?: boolean;
    flat?: boolean;
    /** Selected: tinted and marked. */
    active?: boolean;
    tag?: string;
  }>(),
  { depth: 0, lit: undefined, open: undefined, flat: false, active: false, tag: "div" },
);
const attrs = useAttrs();

// The insets still read --tree-inset and --tree-inset-end, which rows not moved to classes set.
const BASE =
  "tree-item flex items-center gap-5 min-h-row pl-[var(--tree-inset,var(--s5))] pr-[var(--tree-inset-end,var(--s8))] cursor-default transition-[background-color] hover:bg-bg-hover";
</script>

<template>
  <component :is="tag" v-bind="{ ...attrs, class: cn(BASE, active && 'active bg-bg-selected hover:bg-bg-selected shadow-[var(--selected-mark)]', attrs.class) }">
    <TreeIndent :depth="depth" :lit="lit" />
    <span v-if="!flat" class="inline-flex shrink-0 w-fold"
      ><slot name="fold"><FoldChevron v-if="open !== undefined" :open="open" /></slot
    ></span>
    <slot />
  </component>
</template>
