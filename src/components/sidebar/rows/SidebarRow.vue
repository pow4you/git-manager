<script setup lang="ts">
// Box: one line of the sidebar list: a tree row (see TreeItem) with the sidebar's insets. Handlers
// and classes fall through; the `fold` slot holds a parent branch's fold button.
import TreeItem from "@/components/ui/tree/TreeItem.vue";

// `open` stays unset (not false) on rows that do not fold.
withDefaults(defineProps<{ depth?: number; open?: boolean; flat?: boolean }>(), { depth: 0, open: undefined });
</script>

<template>
  <TreeItem class="branch" :depth="depth" :open="open" :flat="flat">
    <template v-if="$slots.fold" #fold><slot name="fold" /></template>
    <slot />
  </TreeItem>
</template>

<style scoped>
/* Room on the left for the checked-out branch's dot. */
.branch {
  --tree-inset: var(--s13);
  --tree-inset-end: var(--s13);
  position: relative;
}
</style>
