<script setup lang="ts">
// Box: one commit of the graph: lanes, branch labels, subject, author and date. Click selects it,
// right-click opens its menu; it can be dragged onto a branch, or onto another commit of the
// branch to reorder. While a graph search shows, rows that do not match are dimmed.
import { computed } from "vue";
import type { Row } from "@/api";
import { WORK_TREE } from "@/api";
import type { DropDetail } from "@/drag";
import { startDrag } from "@/drag";
import { t } from "@/i18n";
import { openRowMenu, openStashMenu } from "@/menus";
import { useGraphSearchStore } from "@/stores/graphSearch";
import { useHistoryStore } from "@/stores/history";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import GraphLanes from "./GraphLanes.vue";
import { bubbles } from "@/graphRefs";
import { laneColor } from "./geometry";
import RefBubble from "./RefBubble.vue";
import RowAuthor from "./RowAuthor.vue";
import RowDate from "./RowDate.vue";
import MergeFold from "./MergeFold.vue";
import RowSha from "./RowSha.vue";
import RowText from "./RowText.vue";

const props = defineProps<{ row: Row }>();
const history = useHistoryStore();
const search = useGraphSearchStore();
const operations = useOperationsStore();
const repo = useRepoStore();

const isWorkTree = computed(() => props.row.hash === WORK_TREE);
/** Commits of the checked-out branch can be dragged onto each other to reorder (two or more). */
const reorderable = computed(() => repo.ownCommits.length > 1 && repo.ownCommits.includes(props.row.hash));

function select() {
  void history.select(props.row.hash);
}

function menu(e: MouseEvent) {
  select();
  const stash = props.row.stash && repo.stashes.find((s) => s.hash === props.row.hash);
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

function drag(e: PointerEvent) {
  if (isWorkTree.value || props.row.stash) return;
  const tags = reorderable.value ? ["commit", "chain"] : ["commit"];
  startDrag(e, { tags, id: props.row.hash, label: `${props.row.hash.slice(0, 7)} ${props.row.subject}` });
}
</script>

<template>
  <div
    class="row"
    :class="{
      selected: row.hash === history.selected,
      worktree: isWorkTree,
      unmatched: dimmed,
      stash: !!row.stash,
      match: search.active && search.isMatch(row.hash),
    }"
    :data-accept="reorderable ? 'chain' : undefined"
    :data-drop-id="row.hash"
    :data-hint-commit="t('history.graph.reorderHint')"
    @click="select"
    @contextmenu.prevent="menu"
    @pointerdown="drag"
    @gm-drop="operations.reorder(($event as CustomEvent<DropDetail>).detail.payload.id, row.hash)"
  >
    <GraphLanes class="lanes-cell" :row="row" />
    <div class="subject">
      <MergeFold v-if="isMerge" :row="row" />
      <RefBubble
        v-for="b in bubbles(row.refs)"
        :key="b.kind + b.text"
        class="ref"
        :bubble="b"
        :color="laneColor(row.col)"
        @hover="history.hover"
      />
      <RowText class="text" :row="row" />
      <span v-if="row.stash?.branch" class="note muted">{{ t("history.graph.stashOn", { branch: row.stash.branch }) }}</span>
      <span v-if="row.shallow" class="note muted" :title="t('history.graph.shallowTitle')">{{ t("history.graph.shallow") }}</span>
    </div>
    <RowAuthor :author="row.author" :email="row.email" />
    <RowSha v-if="!isWorkTree && !row.stash" :hash="row.hash" />
    <span v-else class="sha-space" />
    <RowDate v-if="!isWorkTree" :time="row.time" />
    <span v-else class="date-space" />
  </div>
</template>

<style scoped>
.row {
  display: flex;
  /* Cut off sideways only: the lanes reach a pixel into the rows above and below. */
  overflow-x: clip;
  overflow-y: visible;
  align-items: center;
  padding-right: var(--s13);
  cursor: default;
}

.row:hover {
  background: var(--bg-hover);
}

.row.unmatched > * {
  opacity: 0.35;
}

.row.match .text {
  font-weight: 600;
}

.row.selected {
  background: var(--bg-selected);
  box-shadow: var(--selected-mark);
}

/* When space runs out the message gives way first, down to a least width, and then the lanes are
   cut off on the right; the columns keep their place from the right edge either way. */
.lanes-cell {
  flex: 0 1 auto;
  min-width: 0;
}

.subject {
  flex: 1;
  min-width: var(--min-message);
  margin-left: var(--s8);
  padding-right: var(--s8);
  display: flex;
  align-items: center;
  gap: var(--s5);
  overflow: hidden;
}

/* Branch labels give way to the subject when space is short. */
.ref {
  flex: 0 1 auto;
  min-width: 1.5rem;
  max-width: 10rem;
  overflow: hidden;
}

.text {
  flex: 1 0 7.5rem;
}

.note {
  flex: none;
  font-size: var(--fs-xs);
  white-space: nowrap;
}

.stash .text {
  font-style: italic;
}

.worktree .text {
  font-style: italic;
  color: var(--text-muted);
}

.worktree.selected .text {
  color: var(--text);
}

.sha-space {
  flex: none;
  width: var(--col-sha);
}

.date-space {
  flex: none;
  width: var(--col-date);
}
</style>
