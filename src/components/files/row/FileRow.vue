<script setup lang="ts">
// Box: a file: guides, staging checkbox, icon, name, line count, status letter and Open. A click
// selects it.
import type { FileRow } from "@/fileTree";
import { useTree } from "../treeContext";
import FileIcon from "./FileIcon.vue";
import LineCounts from "./LineCounts.vue";
import OpenFileButton from "./OpenFileButton.vue";
import StatusLetter from "./StatusLetter.vue";
import TreeCheckbox from "./TreeCheckbox.vue";
import TreeGuides from "./TreeGuides.vue";
import TreeName from "./TreeName.vue";
import TreeRow from "./TreeRow.vue";

const props = defineProps<{ row: FileRow }>();
const tree = useTree();
</script>

<template>
  <TreeRow
    class="file"
    :data-path="props.row.key"
    :aria-selected="props.row.key === tree.selected"
    :class="{ active: props.row.key === tree.selected }"
    :title="props.row.file.title ?? props.row.file.path"
    @click="tree.select(props.row.key)"
  >
    <TreeGuides :parents="props.row.parents" />
    <span class="chevron-space" />
    <TreeCheckbox v-if="tree.checkable" :files="[props.row.file]" />
    <FileIcon :path="props.row.key" :class="{ faded: props.row.file.status === 'D' }" />
    <TreeName class="grow">{{ props.row.label }}</TreeName>
    <LineCounts :lines="props.row.file.lines" />
    <StatusLetter :status="props.row.file.status" :title="props.row.file.statusTitle" />
    <OpenFileButton v-if="tree.openable" class="open" :file="props.row.file" />
  </TreeRow>
</template>

<style scoped>
.grow {
  flex: 1;
  min-width: 0;
}

.chevron-space {
  flex: none;
  width: 0.875rem;
}

/* Deleted files: the icon fades with the row's meaning. */
.faded {
  opacity: 0.5;
}

/* Open shows on the hovered and the selected row. */
.open {
  opacity: 0;
}

.row:hover .open,
.row.active .open,
.open:focus-visible {
  opacity: 1;
}
</style>
