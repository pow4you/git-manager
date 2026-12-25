<script setup lang="ts">
// Box: one local branch. Click shows it in History, double-click switches to it, right-click opens its menu; it can be dragged,
// and a branch or commit dropped on it merges, moves or copies.
import { LockIcon } from "@lucide/vue";
import { computed } from "vue";
import type { BranchTreeRow } from "@/branchTree";
import type { DropDetail } from "@/drag";
import { startDrag } from "@/drag";
import { t } from "@/i18n";
import { dropOnBranch, openBranchMenu, switchToBranch } from "@/menus";
import { useSidebarStore } from "@/stores/sidebar";
import StarButton from "@/components/ui/StarButton.vue";
import BranchMoreButton from "../branch/BranchMoreButton.vue";
import ChecksDot from "../branch/ChecksDot.vue";
import HiddenTag from "../branch/HiddenTag.vue";
import PrBadge from "../branch/PrBadge.vue";
import PromoteButton from "../branch/PromoteButton.vue";
import StackMark from "../branch/StackMark.vue";
import StatusTag from "../branch/StatusTag.vue";
import WorktreeTag from "../branch/WorktreeTag.vue";
import UpstreamCount from "@/components/ui/UpstreamCount.vue";
import FoldToggle from "./FoldToggle.vue";
import RowName from "@/components/ui/RowName.vue";
import HeadDot from "./HeadDot.vue";
import SidebarRow from "./SidebarRow.vue";
import ItemCount from "@/components/ui/ItemCount.vue";
import Button from "@/components/ui/Button.vue";
import { useHistoryVM } from "@/viewmodels/history";
import { useBranchesVM } from "@/viewmodels/branches";
import { relativeTime } from "@/format";
import { useRewriteVM } from "@/viewmodels/rewrite";

const props = defineProps<{ row: BranchTreeRow; nested: boolean }>();
const history = useHistoryVM();
const branchesVM = useBranchesVM();
const sidebar = useSidebarStore();
const rewrite = useRewriteVM();

const b = computed(() => props.row.b);
const title = computed(() => {
  const parent = branchesVM.branchInfo?.parents[b.value.branch];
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
    <!-- The name keeps some room; the "changes" pill gives way first. -->
    <RowName class="min-w-[2rem]!" :class="{ 'font-semibold': b.isHead }">{{ row.label }}</RowName>
    <StarButton
      :on="branchesVM.isFavourite(b)"
      :title="t(branchesVM.isFavourite(b) ? 'sidebar.star.remove' : 'sidebar.star.add')"
      @click.stop="branchesVM.toggleFavourite(b)"
      @pointerdown.stop
    />
    <ItemCount v-if="row.under && sidebar.folded.has(b.branch)" :count="row.under" />
    <!-- A branch that should not get direct commits. -->
    <LockIcon
      v-if="branchesVM.roles?.protected.has(b.branch)"
      class="lock shrink-0 text-muted"
      :size="11"
      :aria-label="t('sidebar.protected')"
      :title="t('sidebar.protectedTitle')"
    />
    <HiddenTag :branch="b" />
    <BranchMoreButton :branch="b" />
    <!-- A period branch whose period is over: merges it into integration, starts the next. -->
    <Button
      v-if="branchesVM.roles?.ended.includes(b.branch)"
      class="shrink-0 py-0 px-5 text-10 leading-pill"
      :title="t('sidebar.closeTitle', { branch: b.branch, integration: branchesVM.roles.integration ?? '', next: branchesVM.roles.currentPeriod ?? '' })"
      @click.stop="branchesVM.closePeriod(b.branch)"
    >
      {{ t("sidebar.close") }}
    </Button>
    <PromoteButton :branch="b" />
    <!-- Its commits fall into independent changes: opens Resplit with them sorted. -->
    <Button
      v-if="branchesVM.groupCounts[b.branch]"
      variant="quiet"
      class="groups min-w-[1.25rem] shrink-[99] py-0 px-5 rounded-full align-middle text-10 leading-pill bg-bg border-border text-accent hover:enabled:bg-bg-hover"
      :title="t('sidebar.groupsTitle', { n: branchesVM.groupCounts[b.branch] })"
      @click.stop="rewrite.resplit(b.branch, { sorted: true })"
    >
      <!-- Without room for the word it wraps out of sight and the number stays. -->
      <span class="flex flex-wrap justify-center gap-x-[0.25em] h-[1lh] min-w-0 overflow-hidden"
        ><span>{{ branchesVM.groupCounts[b.branch] }}</span
        ><span>{{ t("sidebar.groups", branchesVM.groupCounts[b.branch]) }}</span></span
      >
    </Button>
    <PrBadge :branch="b" />
    <ChecksDot :branch="b" />
    <UpstreamCount v-if="b.ahead" direction="ahead" :count="b.ahead" />
    <UpstreamCount v-if="b.behind" direction="behind" :count="b.behind" />
    <StackMark :branch="b" />
    <WorktreeTag :branch="b" />
    <StatusTag :branch="b" />
  </SidebarRow>
</template>
