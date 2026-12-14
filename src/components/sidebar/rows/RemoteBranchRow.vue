<script setup lang="ts">
// Box: one branch of a remote. Click shows it in History, right-click opens its menu; it can be
// dragged onto a local branch to merge.
import { computed } from "vue";
import { relativeTime } from "@/api";
import type { BranchTreeRow } from "@/branchTree";
import { startDrag } from "@/drag";
import { t } from "@/i18n";
import { openBranchMenu } from "@/menus";
import { useBranchesStore } from "@/stores/branches";
import { useHistoryStore } from "@/stores/history";
import StarButton from "@/components/ui/StarButton.vue";
import BranchMoreButton from "../branch/BranchMoreButton.vue";
import ChecksDot from "../branch/ChecksDot.vue";
import PrBadge from "../branch/PrBadge.vue";
import StatusTag from "../branch/StatusTag.vue";
import RowName from "./RowName.vue";
import SidebarRow from "./SidebarRow.vue";

const props = defineProps<{ row: BranchTreeRow; nested: boolean }>();
const history = useHistoryStore();
const branches = useBranchesStore();

const b = computed(() => props.row.b);
const title = computed(() => `${b.value.name}\n${t("sidebar.lastCommit", { when: relativeTime(b.value.lastCommit) })}`);
</script>

<template>
  <SidebarRow
    :depth="row.depth"
    :title="title"
    @pointerdown="startDrag($event, { tags: ['branch'], id: b.name, label: b.name })"
    @click="history.showBranch(b)"
    @mouseenter="history.hover(b.name)"
    @mouseleave="history.hover(null)"
    @contextmenu.prevent.stop="openBranchMenu(b, $event.clientX, $event.clientY)"
  >
    <span v-if="nested" class="fold-space" />
    <RowName>{{ row.label }}</RowName>
    <StarButton
      :on="branches.isFavourite(b)"
      :title="t(branches.isFavourite(b) ? 'sidebar.star.remove' : 'sidebar.star.add')"
      @click.stop="branches.toggleFavourite(b)"
      @pointerdown.stop
    />
    <BranchMoreButton :branch="b" />
    <PrBadge :branch="b" />
    <ChecksDot :branch="b" />
    <StatusTag :branch="b" />
  </SidebarRow>
</template>

<style scoped>
.fold-space {
  flex: none;
  width: 0.875rem;
  margin-right: calc(var(--s2) * -1);
}

.branch:hover .more {
  display: inline-flex;
  align-items: center;
}

.branch:hover .star {
  visibility: visible;
}
</style>
