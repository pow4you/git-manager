<script setup lang="ts">
// Box: the commit graph. Only the rows in view (plus some) are drawn; Up and Down move the
// selection, Shift+Left and Shift+Right take it to the lane next to it, Left and Right fold and
// unfold a merge. A screen reader hears it as a list, one label per commit. Scrolls when the history store asks (reveal a commit, back to the top).
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { t } from "@/i18n";
import { display } from "@/display";
import { useForgeVM } from "@/viewmodels/forge";
import { columnsThatFit, widthStyle } from "@/stores/graphColumns";
import { rowId } from "@/graphLabel";
import { laneStep } from "@/laneSteps";
import GraphHeader from "./GraphHeader.vue";
import GraphRow from "./GraphRow.vue";
import { rowPx } from "./geometry";
import { useHistoryVM } from "@/viewmodels/history";
import Skeleton from "@/components/ui/Skeleton.vue";
import { useSyncVM } from "@/viewmodels/sync";

const OVERSCAN = 10;

const history = useHistoryVM();
const sync = useSyncVM();
const forge = useForgeVM();
const columns = useHistoryVM().columns;

const rows = computed(() => history.graph?.rows ?? []);
const truncated = computed(() => history.graph?.truncated ?? false);

const scroller = ref<HTMLElement | null>(null);
const scrollTop = ref(0);
const viewHeight = ref(600);
// The row list's scrollbar width: the header leaves the same gap so its titles stay over the columns.
const gutter = ref(0);
const paneWidth = ref(Infinity);
// Columns have the width set by dragging. When the pane is narrow the message gives way at first;
// then the hash, the author and the date go, in that order, so the message stays readable.
const scale = computed(() => display.textScale / 100);
const shown = computed(() => columnsThatFit(columns.current(), scale.value, paneWidth.value));
const boxStyle = computed(() => ({ ...widthStyle(columns.current(), scale.value), "--scrollbar": `${gutter.value}px` }));

const visible = computed(() => {
  const start = Math.max(0, Math.floor(scrollTop.value / rowPx.value) - OVERSCAN);
  const end = Math.min(
    rows.value.length,
    Math.ceil((scrollTop.value + viewHeight.value) / rowPx.value) + OVERSCAN,
  );
  return rows.value
    .slice(start, end)
    .map((row, i) => ({ row, index: start + i }));
});

watch(visible, (v) => forge.wantAuthors(v.map((x) => x.row)), { immediate: true });

// Near the end of the loaded rows, the next page of older commits loads.
const NEAR_END = 200;
watch(visible, (v) => {
  const last = v.length ? v[v.length - 1].index : 0;
  if (truncated.value && last >= rows.value.length - NEAR_END) void history.loadMoreHistory();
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
    paneWidth.value = el?.clientWidth || Infinity;
    gutter.value = el ? el.offsetWidth - el.clientWidth : 0;
  });
  observer.observe(scroller.value);
});
onBeforeUnmount(() => observer?.disconnect());

function scrollToIndex(index: number) {
  const el = scroller.value;
  if (!el || index < 0) return;
  const top = index * rowPx.value;
  if (top < el.scrollTop) el.scrollTop = top;
  else if (top + rowPx.value > el.scrollTop + el.clientHeight)
    el.scrollTop = top - el.clientHeight + rowPx.value * 3;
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

// A denser list or larger text moves every row: keep the one at the top where it was.
watch(rowPx, (now, before) => {
  const el = scroller.value;
  if (!el) return;
  const top = (el.scrollTop / before) * now;
  void nextTick(() => (el.scrollTop = top));
});

/** The selected row's element, for the screen reader; only when it is drawn. */
const active = computed(() => {
  const row = visible.value.find((x) => x.row.hash === history.selected)?.row;
  return row && rowId(row.hash);
});

function goTo(index: number) {
  const row = rows.value[index];
  if (!row) return;
  void history.select(row.hash);
  scrollToIndex(index);
}

function onKey(e: KeyboardEvent) {
  if (e.shiftKey && !e.ctrlKey && !e.metaKey && !e.altKey && (e.key === "ArrowLeft" || e.key === "ArrowRight")) {
    e.preventDefault();
    const from = rows.value.findIndex((r) => r.hash === history.selected);
    goTo(from < 0 ? 0 : laneStep(rows.value, from, e.key === "ArrowLeft" ? -1 : 1));
    return;
  }
  // On a selected merge, ← folds it and → unfolds it (Fork).
  if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
    const row = rows.value.find((r) => r.hash === history.selected);
    if (!row || row.parents.length < 2 || row.stash) return;
    const fold = e.key === "ArrowLeft";
    if (fold === (row.folded === null)) {
      e.preventDefault();
      history.setFolded([row.hash], fold);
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
  goTo(next);
}
</script>

<template>
  <div class="graph-box [--min-message:4rem] flex flex-col min-w-0 min-h-0 h-full overflow-hidden" :style="boxStyle">
    <GraphHeader :columns="shown" :scale="scale" />
    <div
      ref="scroller"
      class="graph relative flex-1 min-h-0 overflow-auto outline-none focus-visible:outline-solid focus-visible:outline-accent focus-visible:-outline-offset-1"
      tabindex="0"
      role="listbox"
      :aria-label="t('history.graph.label')"
      :aria-activedescendant="active"
      @scroll="onScroll"
      @keydown="onKey"
    >
      <Skeleton v-if="!history.graph && sync.loading" class="py-8 px-13" :label="t('history.graph.loading')" shape="list" :n="12" />
      <div v-else-if="rows.length === 0" class="p-21 text-muted">
        {{ t("history.graph.empty") }}
      </div>
      <!-- Rows are placed by translateY; only those in view exist. -->
      <div
        class="relative"
        role="presentation"
        :style="{ height: rows.length * rowPx + (truncated ? rowPx : 0) + 'px' }"
      >
        <GraphRow
          v-for="{ row, index } in visible"
          :key="row.hash"
          class="absolute inset-x-0 h-row"
          :row="row"
          :columns="shown"
          :aria-posinset="index + 1"
          :aria-setsize="truncated ? -1 : rows.length"
          :style="{ transform: `translateY(${index * rowPx}px)` }"
        />
        <div
          v-if="truncated"
          role="presentation"
          class="absolute inset-x-0 h-row flex items-center pl-13 italic text-muted cursor-default hover:bg-bg-hover"
          :style="{ transform: `translateY(${rows.length * rowPx}px)` }"
          @click="history.loadMoreHistory()"
        >
          {{ history.loadingOlder ? t("history.graph.loadingOlder") : t("history.graph.truncated", { n: rows.length }) }}
        </div>
      </div>
    </div>
  </div>
</template>
