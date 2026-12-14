<script setup lang="ts">
// Element: a folder of branches (the part of their names before a slash). Click anywhere to open it.
import { computed } from "vue";
import type { FolderTreeRow } from "@/branchTree";
import { t } from "@/i18n";
import { useSidebarStore } from "@/stores/sidebar";
import FolderLabel from "@/components/ui/tree/FolderLabel.vue";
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
  <SidebarRow
    class="folder"
    :depth="row.depth"
    :open="row.open"
    :aria-expanded="row.open"
    :title="title"
    @click="sidebar.toggleFold(row.key)"
  >
    <FolderLabel :open="row.open">{{ row.label }}</FolderLabel>
    <UnderCount v-if="!row.open" :count="row.count" />
  </SidebarRow>
</template>
