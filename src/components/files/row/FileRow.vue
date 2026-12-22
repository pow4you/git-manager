<script setup lang="ts">
// Box: a file: guides, staging checkbox, icon (faded when deleted), name, line count, its status
// letter (A, M, D, R, C, T, U, ?) coloured by what happened to it, and Open, which opens the
// current version in the IDE (disabled for a deleted file) and shows on the hovered and the
// selected row. A click selects it, right-click opens its menu; the selected row is outlined while
// the tree has keyboard focus.
import { SquareArrowOutUpRightIcon } from "@lucide/vue";
import { computed } from "vue";
import type { FileRow } from "@/fileTree";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import RowName from "@/components/ui/RowName.vue";
import TreeItem from "@/components/ui/tree/TreeItem.vue";
import { openFileMenu } from "@/menus";
import { litGuides, useTree } from "../treeContext";
import FileIcon from "./FileIcon.vue";
import LineCounts from "./LineCounts.vue";
import TreeCheckbox from "./TreeCheckbox.vue";
import { useAppVM } from "@/viewmodels/app";

const props = defineProps<{ row: FileRow }>();
const tree = useTree();
const settings = useAppVM();
const active = computed(() => props.row.key === tree.selected);

const STATUS_COLOUR: Record<string, string> = {
  A: "text-ok",
  "?": "text-ok",
  D: "text-danger",
  U: "text-danger",
  M: "text-status-modified",
  T: "text-status-modified",
  R: "text-status-renamed",
  C: "text-status-renamed",
};
const FOCUSED = "group-focus-visible/tree:outline-1 group-focus-visible/tree:outline-accent group-focus-visible/tree:-outline-offset-1";
</script>

<template>
  <TreeItem
    tag="li"
    role="treeitem"
    class="file group/row"
    :class="active && FOCUSED"
    :depth="props.row.parents.length"
    :lit="litGuides(tree, props.row.parents)"
    :active="active"
    :data-path="props.row.key"
    :aria-selected="active"
    :title="props.row.file.title ?? props.row.file.path"
    @click="tree.select(props.row.key)"
    @contextmenu.prevent.stop="openFileMenu(props.row.file, $event.clientX, $event.clientY)"
  >
    <TreeCheckbox v-if="tree.checkable" :files="[props.row.file]" />
    <FileIcon :path="props.row.key" :class="{ 'opacity-50': props.row.file.status === 'D' }" />
    <RowName>{{ props.row.label }}</RowName>
    <LineCounts :lines="props.row.file.lines" />
    <span
      class="flex-none w-fold font-mono text-10 font-semibold text-center"
      :class="STATUS_COLOUR[props.row.file.status]"
      :title="props.row.file.statusTitle ?? props.row.file.status"
      >{{ props.row.file.status }}</span
    >
    <Button
      v-if="tree.openable"
      variant="quiet"
      icon
      class="w-[1.25rem] h-[1.25rem] text-muted hover:enabled:text-accent opacity-0 group-hover/row:opacity-100 focus-visible:opacity-100"
      :class="active && 'opacity-100'"
      :disabled="props.row.file.noOpen"
      :title="props.row.file.noOpen ? t('files.deleted') : t('files.openTitle', { ide: settings.ideName })"
      :aria-label="t('files.openLabel', { path: props.row.file.path, ide: settings.ideName })"
      @click.stop="tree.open(props.row.file.path)"
    >
      <SquareArrowOutUpRightIcon :size="13" aria-hidden="true" />
    </Button>
  </TreeItem>
</template>
