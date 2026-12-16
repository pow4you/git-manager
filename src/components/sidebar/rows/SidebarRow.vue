<script setup lang="ts">
// Box: one line of the sidebar list: a tree row (see TreeItem) with the sidebar's insets, room on
// the left for the checked-out branch's dot. Handlers and classes fall through; the `fold` slot
// holds a parent branch's fold button. It is the hover group "row": what shows only while the row
// is hovered (the star, "...") uses group-hover/row.
import TreeItem from "@/components/ui/tree/TreeItem.vue";

// `open` stays unset (not false) on rows that do not fold.
withDefaults(defineProps<{ depth?: number; open?: boolean; flat?: boolean }>(), { depth: 0, open: undefined });
</script>

<template>
  <TreeItem class="branch group/row relative pl-13 pr-13" :depth="depth" :open="open" :flat="flat">
    <template v-if="$slots.fold" #fold><slot name="fold" /></template>
    <slot />
  </TreeItem>
</template>
