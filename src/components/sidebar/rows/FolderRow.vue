<script setup lang="ts">
// Element: a folder of branches (the part of their names before a slash). Click anywhere to open it.
import { FolderIcon, FolderOpenIcon } from "lucide-vue-next";
import { computed } from "vue";
import type { FolderTreeRow } from "@/branchTree";
import { t } from "@/i18n";
import { useSidebarStore } from "@/stores/sidebar";
import FoldChevron from "@/components/ui/FoldChevron.vue";
import RowName from "./RowName.vue";
import SidebarRow from "./SidebarRow.vue";
import UnderCount from "./UnderCount.vue";

const props = defineProps<{ row: FolderTreeRow; remote?: string }>();
const sidebar = useSidebarStore();

const title = computed(() => {
  const path = props.remote ? `${props.remote}/${props.row.path}` : props.row.path;
  return t("sidebar.folderTitle", { path }, props.row.count);
});
</script>

<template>
  <SidebarRow class="folder" :depth="row.depth" :title="title" @click="sidebar.toggleFold(row.key)">
    <FoldChevron :open="row.open" />
    <component :is="row.open ? FolderOpenIcon : FolderIcon" class="folder-icon" :size="13" aria-hidden="true" />
    <RowName>{{ row.label }}</RowName>
    <UnderCount v-if="!row.open" :count="row.count" />
  </SidebarRow>
</template>

<style scoped>
.folder {
  cursor: pointer;
}

.folder .name {
  color: var(--text-muted);
}

.folder-icon {
  flex: none;
  margin-right: calc(var(--s2) * -1);
  color: var(--text-muted);
}
</style>
