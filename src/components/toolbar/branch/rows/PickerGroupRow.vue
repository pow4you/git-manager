<script setup lang="ts">
// Element: the header of a group (Recent, Local, a remote, Tags): a tree row one level above its
// branches, so their guide line hangs from its chevron. A click folds it.
import ItemCount from "@/components/ui/ItemCount.vue";
import TreeItem from "@/components/ui/tree/TreeItem.vue";

defineProps<{ label: string; count: number; open: boolean }>();
</script>

<template>
  <TreeItem class="group" :open="open" role="button" :aria-expanded="open">
    <span class="label">{{ label }}</span>
    <ItemCount :count="count" />
  </TreeItem>
</template>

<style scoped>
.group {
  --tree-inset: var(--s8);
  --tree-inset-end: var(--s5);
  margin-top: var(--s5);
  border-radius: 0.25rem;
  font-size: var(--fs-xs);
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  color: var(--text-muted);
}

.group:hover {
  color: var(--text);
}
</style>
