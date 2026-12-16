<script setup lang="ts">
// Box: the commit graph. Only the rows in view (plus some) are drawn; Up and Down move the
// selection. Scrolls when the history store asks (reveal a commit, back to the top).
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { t } from "@/i18n";
import { useAuthorsStore } from "@/stores/authors";
import { useGraphColumnsStore, widthStyle } from "@/stores/graphColumns";
import { useHistoryStore } from "@/stores/history";
import { useRepoStore } from "@/stores/repo";
import GraphHeader from "./GraphHeader.vue";
import GraphRow from "./GraphRow.vue";
import { ROW } from "./geometry";

const OVERSCAN = 10;

const history = useHistoryStore();
const repo = useRepoStore();
const authors = useAuthorsStore();
const columns = useGraphColumnsStore();

const rows = computed(() => repo.graph?.rows ?? []);
const truncated = computed(() => repo.graph?.truncated ?? false);

const scroller = ref<HTMLElement | null>(null);
const scrollTop = ref(0);
const viewHeight = ref(600);
// The row list's scrollbar width: the header leaves the same gap so its titles stay over the columns.
const gutter = ref(0);
// Columns always have the width set by dragging; when the pane is narrow the message gives way and
// then the lanes are cut off (see GraphRow), so the columns never move.
const boxStyle = computed(() => ({ ...widthStyle(columns.current()), "--scrollbar": `${gutter.value}px` }));

const visible = computed(() => {
  const start = Math.max(0, Math.floor(scrollTop.value / ROW) - OVERSCAN);
  const end = Math.min(
    rows.value.length,
    Math.ceil((scrollTop.value + viewHeight.value) / ROW) + OVERSCAN,
  );
  return rows.value
    .slice(start, end)
    .map((row, i) => ({ row, index: start + i }));
});

watch(visible, (v) => authors.want(v.map((x) => x.row)), { immediate: true });

// Near the end of the loaded rows, the next page of older commits loads.
const NEAR_END = 200;
watch(visible, (v) => {
  const last = v.length ? v[v.length - 1].index : 0;
  if (truncated.value && last >= rows.value.length - NEAR_END) void repo.loadMoreHistory();
});

function onScroll() {
  if (scroller.value) scrollTop.value = scroller.value.scrollTop;
}

let observer: ResizeObserver | null = null;
onMounted(() => {
  if (!scroller.value) return;
  observer = new ResizeObserver(() => {
    const el = scroller.value;
    viewHeight.value = el?.clientHeight ?? 600;
    gutter.value = el ? el.offsetWidth - el.clientWidth : 0;
  });
  observer.observe(scroller.value);
});
onBeforeUnmount(() => observer?.disconnect());

function scrollToIndex(index: number) {
  const el = scroller.value;
  if (!el || index < 0) return;
  const top = index * ROW;
  if (top < el.scrollTop) el.scrollTop = top;
  else if (top + ROW > el.scrollTop + el.clientHeight)
    el.scrollTop = top - el.clientHeight + ROW * 3;
}

watch(
  () => history.reveal,
  (r) => r && scrollToIndex(rows.value.findIndex((x) => x.hash === r.hash)),
);
watch(
  () => history.scrollTop,
  () => {
    if (scroller.value) scroller.value.scrollTop = 0;
    scrollTop.value = 0;
  },
);

function onKey(e: KeyboardEvent) {
  // On a selected merge, ← folds it and → unfolds it (Fork).
  if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
    const row = rows.value.find((r) => r.hash === history.selected);
    if (!row || row.parents.length < 2 || row.stash) return;
    const fold = e.key === "ArrowLeft";
    if (fold === (row.folded === null)) {
      e.preventDefault();
      repo.setFolded([row.hash], fold);
    }
    return;
  }
  if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
  e.preventDefault();
  const current = rows.value.findIndex((r) => r.hash === history.selected);
  const next = Math.min(
    rows.value.length - 1,
    Math.max(0, current + (e.key === "ArrowDown" ? 1 : -1)),
  );
  const row = rows.value[next];
  if (row) {
    void history.select(row.hash);
    scrollToIndex(next);
  }
}
</script>

<template>
  <div class="graph-box [--min-message:4rem] flex flex-col min-w-0 min-h-0 h-full overflow-hidden" :style="boxStyle">
    <GraphHeader />
    <div
      ref="scroller"
      class="graph relative flex-1 min-h-0 overflow-auto outline-none"
      tabindex="0"
      @scroll="onScroll"
      @keydown="onKey"
    >
      <div v-if="rows.length === 0" class="p-21 text-muted">
        {{ t("history.graph.empty") }}
      </div>
      <!-- Rows are placed by translateY; only those in view exist. -->
      <div
        class="relative"
        :style="{ height: rows.length * ROW + (truncated ? ROW : 0) + 'px' }"
      >
        <GraphRow
          v-for="{ row, index } in visible"
          :key="row.hash"
          class="absolute inset-x-0 h-row"
          :row="row"
          :style="{ transform: `translateY(${index * ROW}px)` }"
        />
        <div
          v-if="truncated"
          class="absolute inset-x-0 h-row flex items-center pl-13 italic text-muted cursor-default hover:bg-bg-hover"
          :style="{ transform: `translateY(${rows.length * ROW}px)` }"
          @click="repo.loadMoreHistory()"
        >
          {{ repo.loadingOlder ? t("history.graph.loadingOlder") : t("history.graph.truncated", { n: rows.length }) }}
        </div>
      </div>
    </div>
  </div>
</template>
