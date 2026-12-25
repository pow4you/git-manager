<script setup lang="ts">
// Box: one commit of the graph: lanes, branch labels, subject, author and date. Click selects it,
// right-click opens its menu; it can be dragged onto a branch, or onto another commit of the
// branch to reorder. While a graph search shows, rows that do not match are dimmed. On a merge, a
// chevron folds away the commits that came in only through its other parents (and shows how many
// it hides). When space runs out the message gives way first, then the hash,
// author and date columns go (`columns` has those that fit), then the lanes are cut off on the right.
// Another worktree with changes has a dashed row too: double-click opens it.
import { computed } from "vue";
import type { Row } from "@/api";
import { WORK_TREE } from "@/viewmodels/history";
import type { DropDetail } from "@/drag";
import { startDrag } from "@/drag";
import { t } from "@/i18n";
import type { GraphColumn } from "@/stores/graphColumns";
import { openRowMenu, openStashMenu, openWorktreeRowMenu } from "@/menus";
import AvatarImg from "@/components/ui/AvatarImg.vue";
import Button from "@/components/ui/Button.vue";
import FoldChevron from "@/components/ui/tree/FoldChevron.vue";
import { useForgeVM } from "@/viewmodels/forge";


import CommitMarks from "./CommitMarks.vue";
import GraphLanes from "./GraphLanes.vue";
import { bubbles } from "@/graphRefs";
import { rowId, rowLabel } from "@/graphLabel";
import { laneColor } from "./geometry";
import RefBubble from "./RefBubble.vue";
import RowText from "./RowText.vue";
import { useHistoryVM } from "@/viewmodels/history";
import { relativeTime, shortDateTime, shortSha } from "@/format";
import { useSyncVM } from "@/viewmodels/sync";
import { useRewriteVM } from "@/viewmodels/rewrite";
import { useWorktreesVM } from "@/viewmodels/worktrees";

const props = defineProps<{ row: Row; columns: GraphColumn[] }>();
const history = useHistoryVM();
const search = useHistoryVM().graphSearch;
const rewrite = useRewriteVM();
const sync = useSyncVM();
const forge = useForgeVM();

/** Uncommitted changes, here or in another worktree: no commit. */
const isWorkTree = computed(() => props.row.hash === WORK_TREE || !!props.row.worktree);
/** Commits of the checked-out branch can be dragged onto each other to reorder (two or more). */
const reorderable = computed(() => rewrite.ownCommits.length > 1 && rewrite.ownCommits.includes(props.row.hash));

function select() {
  void history.select(props.row.hash);
}

function openOther() {
  if (props.row.worktree) void useWorktreesVM().open(props.row.worktree);
}

function menu(e: MouseEvent) {
  select();
  if (props.row.worktree) return openWorktreeRowMenu(props.row.worktree.path, e.clientX, e.clientY);
  const stash = props.row.stash && sync.stashes.find((s) => s.hash === props.row.hash);
  if (stash) openStashMenu(stash, e.clientX, e.clientY);
  else if (!props.row.stash) openRowMenu(props.row, e.clientX, e.clientY);
}

const isMerge = computed(() => props.row.parents.length > 1 && !props.row.stash);
/** Dimmed while a search shows and it does not match, or while another branch is hovered. */
const dimmed = computed(
  () =>
    (search.active && !search.isMatch(props.row.hash)) ||
    (!!history.highlighted && !history.highlighted.has(props.row.hash)),
);

const selected = computed(() => props.row.hash === history.selected);
const matched = computed(() => search.active && search.isMatch(props.row.hash));
const textClass = computed(() => [
  "text min-w-[4rem] flex-[1_0.01_7.5rem]",
  matched.value && "font-semibold",
  (isWorkTree.value || props.row.stash) && "italic",
  isWorkTree.value && !selected.value && "text-muted",
]);

/** What a screen reader says for the row. */
const label = computed(() => {
  if (isWorkTree.value) return rowLabel(props.row, { workTree: true, changes: sync.files.length });
  return rowLabel(props.row, { unpushed: history.scope.isUnpushed(props.row.hash) });
});

function toggleFold() {
  history.setFolded([props.row.hash], props.row.folded === null);
}

function drag(e: PointerEvent) {
  if (isWorkTree.value || props.row.stash) return;
  const tags = reorderable.value ? ["commit", "chain"] : ["commit"];
  startDrag(e, { tags, id: props.row.hash, label: `${shortSha(props.row.hash)} ${props.row.subject}` });
}
</script>

<template>
  <div
    class="row flex overflow-x-clip transition-[background-color] overflow-y-visible items-center pr-13 cursor-default"
    :class="[
      selected ? 'selected bg-bg-selected shadow-[var(--selected-mark)]' : 'hover:bg-bg-hover',
      { worktree: isWorkTree, 'unmatched *:opacity-35': dimmed, stash: !!row.stash, match: matched },
    ]"
    :id="rowId(row.hash)"
    role="option"
    :aria-selected="selected"
    :aria-label="label"
    :data-accept="reorderable ? 'chain' : undefined"
    :data-drop-id="row.hash"
    :data-hint-commit="t('history.graph.reorderHint')"
    :title="row.worktree ? `${row.worktree.path}\n${t('sidebar.worktree.openHint')}` : undefined"
    @click="select"
    @dblclick="openOther"
    @contextmenu.prevent="menu"
    @pointerdown="drag"
    @gm-drop="rewrite.reorder(($event as CustomEvent<DropDetail>).detail.payload.id, row.hash)"
  >
    <GraphLanes class="min-w-0" :row="row" />
    <div class="flex-1 min-w-[var(--min-message)] ml-8 pr-8 flex items-center gap-5 overflow-hidden">
      <Button
        v-if="isMerge"
        variant="quiet"
        class="merge-fold group/fold flex-none gap-px h-pill py-0 px-2 rounded-[0.25rem] text-10 text-muted hover:enabled:text-fg"
        :class="row.folded !== null && 'folded bg-bg-subtle'"
        :title="row.folded !== null ? t('history.graph.unfold', { n: row.folded }) : t('history.graph.fold')"
        @click.stop="toggleFold"
        @pointerdown.stop
        @dblclick.stop
      >
        <FoldChevron class="group-hover/fold:text-inherit" :open="row.folded === null" />
        <span v-if="row.folded !== null">+{{ row.folded }}</span>
      </Button>
      <RefBubble
        v-for="b in bubbles(row.refs)"
        :key="b.kind + b.text"
        class="min-w-[1.5rem] max-w-[10rem] overflow-hidden"
        :bubble="b"
        :color="laneColor(row.col)"
        @hover="history.hover"
      />
      <CommitMarks :hash="row.hash" />
      <RowText :class="textClass" :row="row" />
      <span v-if="row.worktree?.branch" class="min-w-0 shrink-[9] truncate text-10 text-muted">
        {{ t("history.graph.stashOn", { branch: row.worktree.branch }) }}
      </span>
      <span v-if="row.stash?.branch" class="min-w-0 shrink-[9] truncate text-10 text-muted">
        {{ t("history.graph.stashOn", { branch: row.stash.branch }) }}
      </span>
      <span v-if="row.shallow" class="min-w-0 shrink-[9] truncate text-10 text-muted" :title="t('history.graph.shallowTitle')">
        {{ t("history.graph.shallow") }}
      </span>
    </div>
    <div v-if="columns.includes('author')" class="flex-none w-[var(--col-author)] px-8 flex items-center gap-5 min-w-0 text-muted" :title="row.email">
      <AvatarImg v-if="row.author" v-bind="forge.pictureOf(row.email)" :label="row.author" :size="1" />
      <span class="truncate">{{ row.author }}</span>
    </div>
    <template v-if="columns.includes('sha')">
    <div v-if="!isWorkTree && !row.stash" class="flex-none w-[var(--col-sha)] px-8 overflow-hidden font-mono text-12 whitespace-nowrap text-muted">
      {{ shortSha(row.hash) }}
    </div>
    <span v-else class="flex-none w-[var(--col-sha)]" />
    </template>
    <template v-if="columns.includes('date')">
    <div v-if="!isWorkTree" class="flex-none w-[var(--col-date)] pl-8 text-right truncate text-muted" :title="relativeTime(row.time)">
      {{ shortDateTime(row.time) }}
    </div>
    <span v-else class="flex-none w-[var(--col-date)]" />
    </template>
  </div>
</template>
