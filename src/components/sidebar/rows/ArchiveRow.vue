<script setup lang="ts">
// Box: one archived thing (a deleted branch, a dropped stash, commits from a detached HEAD) and
// when it was archived. The button restores it; right-click also offers Delete forever.
import { ArchiveIcon, ArchiveRestoreIcon, CloudIcon, GitBranchIcon, GitCommitHorizontalIcon, Trash2Icon } from "@lucide/vue";
import type { Component } from "vue";
import { computed } from "vue";
import type { Archived } from "@/gateway/undo";
import { t } from "@/i18n";
import { useMenuStore } from "@/stores/menu";
import { useUndoVM } from "@/viewmodels/undo";
import IconButton from "@/components/ui/IconButton.vue";
import RowName from "@/components/ui/RowName.vue";
import SidebarRow from "./SidebarRow.vue";

const props = defineProps<{ item: Archived }>();
const undo = useUndoVM();

const ICONS: Record<Archived["kind"], Component> = {
  branch: GitBranchIcon,
  remote: CloudIcon,
  stash: ArchiveIcon,
  detached: GitCommitHorizontalIcon,
};

const restoreLabel = computed(() => undo.restoreLabel(props.item));
const title = computed(() => undo.title(props.item));

function openMenu(e: MouseEvent) {
  useMenuStore().open(e.clientX, e.clientY, props.item.name, [
    { icon: ArchiveRestoreIcon, label: restoreLabel.value, run: () => void undo.restore(props.item) },
    "separator",
    { icon: Trash2Icon, label: t("sidebar.archive.forget"), danger: true, run: () => void undo.forget(props.item) },
  ]);
}
</script>

<template>
  <SidebarRow flat :title="title" @contextmenu.prevent.stop="openMenu">
    <component :is="ICONS[item.kind]" :size="13" aria-hidden="true" class="shrink-0 text-muted" />
    <RowName>{{ item.name }}</RowName>
    <span class="shrink-0 text-10 text-muted">{{ undo.when(item) }}</span>
    <IconButton class="size-[1.125rem] shrink-0" :title="restoreLabel" @click.stop="undo.restore(item)">
      <ArchiveRestoreIcon :size="12" aria-hidden="true" />
    </IconButton>
  </SidebarRow>
</template>
