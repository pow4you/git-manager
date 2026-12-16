<script setup lang="ts">
// Box: one line of the branch picker: a tree row (see TreeItem), tinted while highlighted. Rows
// without `open` leave out the fold column; their leading icon stands in it. Clicks and mouse
// moves fall through to the list. Its children can show things on hover or while it is
// highlighted with group-hover/row: and group-aria-selected/row:.
import TreeItem from "@/components/ui/tree/TreeItem.vue";

// `open` stays unset (not false) on rows that do not fold.
withDefaults(defineProps<{ depth?: number; active?: boolean; open?: boolean }>(), { depth: 0, open: undefined });
</script>

<template>
  <TreeItem
    class="group/row pl-8 pr-5 rounded-[0.25rem]"
    :class="active && 'bg-bg-hover'"
    :depth="depth"
    :open="open"
    :flat="open === undefined"
    role="option"
    :aria-selected="active"
  >
    <slot />
  </TreeItem>
</template>
