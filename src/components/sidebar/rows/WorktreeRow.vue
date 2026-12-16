<script setup lang="ts">
// Box: one worktree: its folder, the branch it has checked out, and how many uncommitted changes
// it has. Click shows its commit in History, double-click switches the window to it, right-click
// opens its menu.
import { computed } from "vue";
import type { Worktree } from "@/api";
import { t } from "@/i18n";
import { openWorktreeMenu } from "@/menus";
import { useHistoryStore } from "@/stores/history";
import { useRepoStore } from "@/stores/repo";
import { useWorktreesStore } from "@/stores/worktrees";
import RowName from "@/components/ui/RowName.vue";
import RowBadge from "./RowBadge.vue";
import HeadDot from "./HeadDot.vue";
import SidebarRow from "./SidebarRow.vue";

const props = defineProps<{ worktree: Worktree }>();
const history = useHistoryStore();
const repo = useRepoStore();
const worktrees = useWorktreesStore();

const w = computed(() => props.worktree);
const title = computed(() =>
  [
    w.value.path,
    w.value.branch ? t("sidebar.worktree.onBranch", { branch: w.value.branch }) : t("sidebar.worktree.detached"),
    w.value.current ? t("sidebar.worktree.current") : t("sidebar.worktree.openHint"),
  ].join("\n"),
);

function show() {
  if (w.value.head && repo.graph?.rows.some((r) => r.hash === w.value.head)) history.selectAndReveal(w.value.head);
}
</script>

<template>
  <SidebarRow
    class="worktree-row"
    flat
    :title="title"
    @click="show"
    @dblclick="worktrees.open(w)"
    @contextmenu.prevent.stop="openWorktreeMenu(w, $event.clientX, $event.clientY)"
  >
    <HeadDot v-if="w.current" />
    <RowName :class="{ 'font-semibold': w.current, 'text-muted line-through': w.missing }">{{ w.name }}</RowName>
    <span class="shrink grow-0 min-w-0 max-w-[45%] truncate text-10 text-muted">{{ w.branch ?? w.head?.slice(0, 7) ?? "" }}</span>
    <RowBadge v-if="w.changes" :title="t('sidebar.worktree.changesTitle', { n: w.changes }, w.changes)">
      {{ t("sidebar.worktree.changes", { n: w.changes }, w.changes) }}
    </RowBadge>
    <RowBadge v-if="w.locked !== null" :title="w.locked || undefined">{{ t("sidebar.worktree.locked") }}</RowBadge>
    <RowBadge v-if="w.missing" tone="warn" :title="t('sidebar.worktree.missingTitle')">{{ t("sidebar.worktree.missing") }}</RowBadge>
  </SidebarRow>
</template>
