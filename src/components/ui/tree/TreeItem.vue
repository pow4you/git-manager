<script setup lang="ts">
// Box: one row of any tree (files, the branch sidebar, the branch picker): the indent with its
// guides, the fold column, then the slot. `open` set draws the chevron; unset leaves the column
// empty so leaves line up with folders; `flat` drops the column. The `fold` slot replaces the
// chevron, e.g. with a button. Handlers, classes and attributes fall through.
import FoldChevron from "./FoldChevron.vue";
import TreeIndent from "./TreeIndent.vue";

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
</script>

<template>
  <component :is="tag" class="tree-item" :class="{ active }">
    <TreeIndent :depth="depth" :lit="lit" />
    <span v-if="!flat" class="fold-column"
      ><slot name="fold"><FoldChevron v-if="open !== undefined" :open="open" /></slot
    ></span>
    <slot />
  </component>
</template>

<style scoped>
.tree-item {
  display: flex;
  align-items: center;
  gap: var(--s5);
  min-height: var(--row-height);
  padding: 0 var(--tree-inset-end, var(--s8)) 0 var(--tree-inset, var(--s5));
  cursor: default;
}

.tree-item:hover {
  background: var(--bg-hover);
}

.tree-item.active {
  background: var(--bg-selected);
  box-shadow: var(--selected-mark);
}

.fold-column {
  flex: none;
  display: inline-flex;
  width: var(--fold);
}
</style>
