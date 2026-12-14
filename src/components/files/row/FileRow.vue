<script setup lang="ts">
// Box: a file: guides, staging checkbox, icon, name, line count, status letter and Open. A click
// selects it.
import type { FileRow } from "@/fileTree";
import RowName from "@/components/ui/RowName.vue";
import TreeItem from "@/components/ui/tree/TreeItem.vue";
import { litGuides, useTree } from "../treeContext";
import FileIcon from "./FileIcon.vue";
import LineCounts from "./LineCounts.vue";
import OpenFileButton from "./OpenFileButton.vue";
import StatusLetter from "./StatusLetter.vue";
import TreeCheckbox from "./TreeCheckbox.vue";

const props = defineProps<{ row: FileRow }>();
const tree = useTree();
</script>

<template>
  <TreeItem
    tag="li"
    role="treeitem"
    class="file"
    :depth="props.row.parents.length"
    :lit="litGuides(tree, props.row.parents)"
    :active="props.row.key === tree.selected"
    :data-path="props.row.key"
    :aria-selected="props.row.key === tree.selected"
    :title="props.row.file.title ?? props.row.file.path"
    @click="tree.select(props.row.key)"
  >
    <TreeCheckbox v-if="tree.checkable" :files="[props.row.file]" />
    <FileIcon :path="props.row.key" :class="{ faded: props.row.file.status === 'D' }" />
    <RowName>{{ props.row.label }}</RowName>
    <LineCounts :lines="props.row.file.lines" />
    <StatusLetter :status="props.row.file.status" :title="props.row.file.statusTitle" />
    <OpenFileButton v-if="tree.openable" class="open" :file="props.row.file" />
  </TreeItem>
</template>

<style scoped>
/* Deleted files: the icon fades with the row's meaning. */
.faded {
  opacity: 0.5;
}

/* Open shows on the hovered and the selected row. */
.open {
  opacity: 0;
}

.tree-item:hover .open,
.tree-item.active .open,
.open:focus-visible {
  opacity: 1;
}
</style>
