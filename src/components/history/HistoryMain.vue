<script setup lang="ts">
// Box: the graph search bar while open, the graph, and below it, when a file is previewed, a
// divider and the preview. Escape closes the preview.
import { computed } from "vue";
import { useEscapeLayer } from "@/layers";
import { number, usePersisted } from "@/persisted";
import { useGraphSearchStore } from "@/stores/graphSearch";
import { useHistoryStore } from "@/stores/history";
import SplitDivider from "@/components/ui/SplitDivider.vue";
import GraphView from "./graph/GraphView.vue";
import PreviewPane from "./preview/PreviewPane.vue";
import GraphSearchBar from "./search/GraphSearchBar.vue";

const history = useHistoryStore();
const search = useGraphSearchStore();
/** The graph's share of the height while the preview is open. */
const split = usePersisted("previewSplit", 0.55, number);

useEscapeLayer(history.closePreview, () => history.previewOpen);

const rows = computed(() => {
  const below = history.previewOpen ? `${split.value}fr 0.3125rem ${1 - split.value}fr` : "minmax(0, 1fr)";
  return { gridTemplateRows: search.open ? `auto ${below}` : below };
});
</script>

<template>
  <div class="middle" :style="rows">
    <GraphSearchBar v-if="search.open" />
    <GraphView />
    <template v-if="history.previewOpen">
      <SplitDivider v-model="split" />
      <PreviewPane />
    </template>
  </div>
</template>

<style scoped>
.middle {
  display: grid;
  grid-template-rows: minmax(0, 1fr);
  grid-template-columns: minmax(0, 1fr);
  min-height: 0;
  min-width: 0;
}

.middle > * {
  min-height: 0;
}
</style>
