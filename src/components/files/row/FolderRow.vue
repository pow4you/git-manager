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
    <span class="flex-none w-[0.875rem]" />
    <span v-if="tree.openable" class="flex-none w-[1.5rem]" />
  </TreeItem>
</template>

