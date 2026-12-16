<script setup lang="ts">
// Box: one local branch. Click shows it in History, double-click switches to it, right-click opens its menu; it can be dragged,
// and a branch or commit dropped on it merges, moves or copies.
import { computed } from "vue";
import { relativeTime } from "@/api";
import type { BranchTreeRow } from "@/branchTree";
import type { DropDetail } from "@/drag";
import { startDrag } from "@/drag";
import { t } from "@/i18n";
import { dropOnBranch, openBranchMenu, switchToBranch } from "@/menus";
import { useBranchesStore } from "@/stores/branches";
import { useHistoryStore } from "@/stores/history";
import { useRepoStore } from "@/stores/repo";
import { useSidebarStore } from "@/stores/sidebar";
import StarButton from "@/components/ui/StarButton.vue";
import BranchMoreButton from "../branch/BranchMoreButton.vue";
import ChecksDot from "../branch/ChecksDot.vue";
import ClosePeriodButton from "../branch/ClosePeriodButton.vue";
import GroupsBadge from "../branch/GroupsBadge.vue";
import PrBadge from "../branch/PrBadge.vue";
import PromoteButton from "../branch/PromoteButton.vue";
import ProtectedLock from "../branch/ProtectedLock.vue";
import StatusTag from "../branch/StatusTag.vue";
import WorktreeTag from "../branch/WorktreeTag.vue";
import UpstreamCount from "@/components/ui/UpstreamCount.vue";
import FoldToggle from "./FoldToggle.vue";
import RowName from "@/components/ui/RowName.vue";
import HeadDot from "./HeadDot.vue";
import SidebarRow from "./SidebarRow.vue";
import UnderCount from "./UnderCount.vue";

const props = defineProps<{ row: BranchTreeRow; nested: boolean }>();
const history = useHistoryStore();
const branches = useBranchesStore();
const repo = useRepoStore();
const sidebar = useSidebarStore();

const b = computed(() => props.row.b);
const title = computed(() => {
  const parent = repo.branchInfo?.parents[b.value.branch];
  return [
    b.value.name,
    parent && t("sidebar.branchUnder", { parent }),
    t("sidebar.lastCommit", { when: relativeTime(b.value.lastCommit) }),
    b.value.upstream && t("sidebar.tracks", { upstream: b.value.upstream }),
  ]
    .filter(Boolean)
    .join("\n");
});
</script>

<template>
  <SidebarRow
    :class="{ head: b.isHead }"
    :depth="row.depth"
    :flat="!nested"
    :title="title"
    data-accept="branch commit"
    :data-drop-id="b.branch"
    :data-hint-branch="t('common.dropBranch', { branch: b.branch })"
    :data-hint-commit="t('common.dropCommit', { branch: b.branch })"
    @click="history.showBranch(b)"
    @dblclick="($event.target as HTMLElement).closest('button') || switchToBranch(b)"
    @mouseenter="history.hover(b.branch)"
    @mouseleave="history.hover(null)"
    @contextmenu.prevent.stop="openBranchMenu(b, $event.clientX, $event.clientY)"
    @pointerdown="startDrag($event, { tags: ['branch'], id: b.branch, label: b.branch })"
    @gm-drop="dropOnBranch(($event as CustomEvent<DropDetail>).detail, b.branch)"
  >
    <template v-if="row.under" #fold><FoldToggle :branch="b.branch" :under="row.under" /></template>
    <HeadDot v-if="b.isHead" />
    <RowName>{{ row.label }}</RowName>
    <StarButton
      :on="branches.isFavourite(b)"
      :title="t(branches.isFavourite(b) ? 'sidebar.star.remove' : 'sidebar.star.add')"
      @click.stop="branches.toggleFavourite(b)"
      @pointerdown.stop
    />
    <UnderCount v-if="row.under && sidebar.folded.has(b.branch)" :count="row.under" />
    <ProtectedLock :branch="b" />
    <BranchMoreButton :branch="b" />
    <ClosePeriodButton :branch="b" />
    <PromoteButton :branch="b" />
    <GroupsBadge :branch="b" />
    <PrBadge :branch="b" />
    <ChecksDot :branch="b" />
    <UpstreamCount v-if="b.ahead" direction="ahead" :count="b.ahead" />
    <UpstreamCount v-if="b.behind" direction="behind" :count="b.behind" />
    <WorktreeTag :branch="b" />
    <StatusTag :branch="b" />
  </SidebarRow>
</template>

<style scoped>
.head .name {
  font-weight: 600;
}


.branch:hover .more {
  display: inline-flex;
  align-items: center;
}

.branch:hover .star {
  visibility: visible;
}
</style>
