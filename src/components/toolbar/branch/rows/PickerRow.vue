<script setup lang="ts">
// Box: one line of the branch picker: a tree row (see TreeItem), tinted while highlighted. Rows
// without `open` leave out the fold column; their leading icon stands in it. Clicks and mouse
// moves fall through to the list.
import TreeItem from "@/components/ui/tree/TreeItem.vue";

// `open` stays unset (not false) on rows that do not fold.
withDefaults(defineProps<{ depth?: number; active?: boolean; open?: boolean }>(), { depth: 0, open: undefined });
</script>

<template>
  <TreeItem
    class="row"
    :class="{ highlighted: active }"
    :depth="depth"
    :open="open"
    :flat="open === undefined"
    role="option"
    :aria-selected="active"
  >
    <slot />
  </TreeItem>
</template>

<style scoped>
.row {
  --tree-inset: var(--s8);
  --tree-inset-end: var(--s5);
  border-radius: 0.25rem;
}

.row.highlighted {
  background: var(--bg-hover);
}
</style>
