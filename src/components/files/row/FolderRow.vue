<script setup lang="ts">
// Box: a folder: guides, chevron, staging checkbox, icon, name and its files' line count. A click
// folds it.
import { computed } from "vue";
import type { FolderRow } from "@/fileTree";
import { sumLines } from "@/fileTree";
import { useTree } from "../treeContext";
import FolderChevron from "./FolderChevron.vue";
import FolderGlyph from "./FolderGlyph.vue";
import LineCounts from "./LineCounts.vue";
import TreeCheckbox from "./TreeCheckbox.vue";
import TreeGuides from "./TreeGuides.vue";
import TreeName from "./TreeName.vue";
import TreeRow from "./TreeRow.vue";

const props = defineProps<{ row: FolderRow }>();
const tree = useTree();

const open = computed(() => !tree.collapsed.has(props.row.key));
</script>

<template>
  <TreeRow class="folder" :aria-expanded="open" :title="props.row.key" @click="tree.toggleFolder(props.row.key)">
    <TreeGuides :parents="props.row.parents" />
    <FolderChevron :open="open" />
    <TreeCheckbox v-if="tree.checkable" :files="props.row.files" folder />
    <FolderGlyph :open="open" />
    <TreeName class="grow muted-name">{{ props.row.label }}</TreeName>
    <LineCounts :lines="sumLines(props.row.files)" />
    <span class="status-space" />
    <span v-if="tree.openable" class="open-space" />
  </TreeRow>
</template>

<style scoped>
.grow {
  flex: 1;
  min-width: 0;
}

.muted-name {
  color: var(--text-muted);
}

.status-space {
  flex: none;
  width: 0.875rem;
}

.open-space {
  flex: none;
  width: 1.5rem;
}
</style>
