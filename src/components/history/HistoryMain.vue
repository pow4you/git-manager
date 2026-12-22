<script setup lang="ts">
// Box: the graph search bar while open, what the graph leaves out, the graph, and below it, when a file is previewed, a
// divider and the preview (an uncommitted file, editable like in Changes, or a file of the selected
// commit). Escape closes the preview.
import { computed } from "vue";
import { useEscapeLayer } from "@/layers";
import { number, usePersisted } from "@/persisted";


import DiffView from "@/components/diff/DiffView.vue";
import SplitDivider from "@/components/ui/SplitDivider.vue";
import GraphScopeBar from "./graph/GraphScopeBar.vue";
import GraphView from "./graph/GraphView.vue";
import GraphSearchBar from "./search/GraphSearchBar.vue";
import { useHistoryVM } from "@/viewmodels/history";

const history = useHistoryVM();
const search = useHistoryVM().graphSearch;
/** The graph's share of the height while the preview is open. */
const split = usePersisted("previewSplit", 0.55, number);

useEscapeLayer(history.closePreview, () => history.previewOpen);

const rows = computed(() => {
  const below = history.previewOpen ? `${split.value}fr 0.3125rem ${1 - split.value}fr` : "minmax(0, 1fr)";
  return { gridTemplateRows: search.open ? `auto ${below}` : below };
});
</script>

<template>
  <div class="grid grid-cols-[minmax(0,1fr)] min-h-0 min-w-0 *:min-h-0" :style="rows">
    <GraphSearchBar v-if="search.open" />
    <div class="flex flex-col min-w-0">
      <GraphScopeBar class="flex-none" />
      <GraphView class="flex-1" />
    </div>
    <template v-if="history.previewOpen">
      <SplitDivider v-model="split" />
      <DiffView v-if="history.workTreeFile" class="animate-fade-up" :file="history.workTreeFile" closable />
      <DiffView v-else-if="history.preview" class="animate-fade-up" :commit="history.preview" closable />
    </template>
  </div>
</template>
