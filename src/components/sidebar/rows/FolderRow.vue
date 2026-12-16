<script setup lang="ts">
// Element: a folder of branches (the part of their names before a slash). Click anywhere to open it;
// a local branch dropped on a local folder is renamed into it.
import { computed } from "vue";
import type { FolderTreeRow } from "@/branchTree";
import type { DropDetail } from "@/drag";
import { t } from "@/i18n";
import { dropIntoFolder } from "@/menus";
import { useSidebarStore } from "@/stores/sidebar";
import FolderLabel from "@/components/ui/tree/FolderLabel.vue";
import SidebarRow from "./SidebarRow.vue";
import ItemCount from "@/components/ui/ItemCount.vue";

const props = defineProps<{ row: FolderTreeRow; remote?: string }>();
const sidebar = useSidebarStore();

const title = computed(() => {
  const path = props.remote ? `${props.remote}/${props.row.path}` : props.row.path;
  return t("sidebar.folderTitle", { path }, props.row.count);
});
</script>

<template>
  <SidebarRow
    class="folder"
    :depth="row.depth"
    :open="row.open"
    :aria-expanded="row.open"
    :title="title"
    :data-accept="remote ? undefined : 'branch'"
    :data-hint-branch="remote ? undefined : t('sidebar.dropIntoFolder', { folder: row.path })"
    @click="sidebar.toggleFold(row.key)"
    @gm-drop="dropIntoFolder(($event as CustomEvent<DropDetail>).detail, row.path)"
  >
    <FolderLabel :open="row.open">{{ row.label }}</FolderLabel>
    <ItemCount v-if="!row.open" :count="row.count" />
  </SidebarRow>
</template>
