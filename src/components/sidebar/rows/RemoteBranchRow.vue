<script setup lang="ts">
// Box: one branch of a remote. Click shows it in History, double-click checks it out, right-click opens its menu; it can be
// dragged onto a local branch to merge.
import { computed } from "vue";
import type { BranchTreeRow } from "@/branchTree";
import { startDrag } from "@/drag";
import { t } from "@/i18n";
import { openBranchMenu, switchToBranch } from "@/menus";
import StarButton from "@/components/ui/StarButton.vue";
import BranchMoreButton from "../branch/BranchMoreButton.vue";
import ChecksDot from "../branch/ChecksDot.vue";
import HiddenTag from "../branch/HiddenTag.vue";
import PrBadge from "../branch/PrBadge.vue";
import StatusTag from "../branch/StatusTag.vue";
import RowName from "@/components/ui/RowName.vue";
import SidebarRow from "./SidebarRow.vue";
import { useHistoryVM } from "@/viewmodels/history";
import { useBranchesVM } from "@/viewmodels/branches";
import { relativeTime } from "@/format";

const props = defineProps<{ row: BranchTreeRow; nested: boolean }>();
const history = useHistoryVM();
const branchesVM = useBranchesVM();

const b = computed(() => props.row.b);
const title = computed(() => `${b.value.name}\n${t("sidebar.lastCommit", { when: relativeTime(b.value.lastCommit) })}`);
</script>

<template>
  <SidebarRow
    :depth="row.depth"
    :flat="!nested"
    :title="title"
    @pointerdown="startDrag($event, { tags: ['branch'], id: b.name, label: b.name })"
    @click="history.showBranch(b)"
    @dblclick="($event.target as HTMLElement).closest('button') || switchToBranch(b)"
    @mouseenter="history.hover(b.name)"
    @mouseleave="history.hover(null)"
    @contextmenu.prevent.stop="openBranchMenu(b, $event.clientX, $event.clientY)"
  >
    <RowName>{{ row.label }}</RowName>
    <StarButton
      :on="branchesVM.isFavourite(b)"
      :title="t(branchesVM.isFavourite(b) ? 'sidebar.star.remove' : 'sidebar.star.add')"
      @click.stop="branchesVM.toggleFavourite(b)"
      @pointerdown.stop
    />
    <HiddenTag :branch="b" />
    <BranchMoreButton :branch="b" />
    <PrBadge :branch="b" />
    <ChecksDot :branch="b" />
    <StatusTag :branch="b" />
  </SidebarRow>
</template>
