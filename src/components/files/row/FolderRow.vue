<script setup lang="ts">
// Box: a folder: guides, chevron, staging checkbox, icon, name and its files' line count. A click
// folds it.
import { computed } from "vue";
import type { FolderRow } from "@/fileTree";
import { sumLines } from "@/fileTree";
import FolderLabel from "@/components/ui/tree/FolderLabel.vue";
import TreeItem from "@/components/ui/tree/TreeItem.vue";
import { litGuides, useTree } from "../treeContext";
import LineCounts from "./LineCounts.vue";
import TreeCheckbox from "./TreeCheckbox.vue";

const props = defineProps<{ row: FolderRow }>();
const tree = useTree();

const open = computed(() => !tree.collapsed.has(props.row.key));
</script>

<template>
  <TreeItem
    tag="li"
    role="treeitem"
    class="folder"
    :depth="props.row.parents.length"
    :lit="litGuides(tree, props.row.parents)"
    :open="open"
    :aria-expanded="open"
    :title="props.row.key"
    @click="tree.toggleFolder(props.row.key)"
  >
    <TreeCheckbox v-if="tree.checkable" :files="props.row.files" folder />
    <FolderLabel :open="open">{{ props.row.label }}</FolderLabel>
    <LineCounts :lines="sumLines(props.row.files)" />
    <span class="status-space" />
    <span v-if="tree.openable" class="open-space" />
  </TreeItem>
</template>

<style scoped>
.status-space {
  flex: none;
  width: 0.875rem;
}

.open-space {
  flex: none;
  width: 1.5rem;
}
</style>
