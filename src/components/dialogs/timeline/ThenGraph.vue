<script setup lang="ts">
// Box: the graph as it was at a moment. Only to look at: no menus, no dragging.
import type { Graph } from "@/gateway/history";
import { bubbles } from "@/graphRefs";
import { shortDateTime } from "@/format";
import { t } from "@/i18n";
import { WORK_TREE } from "@/viewmodels/history";
import GraphLanes from "@/components/history/graph/GraphLanes.vue";
import { laneColor } from "@/components/history/graph/geometry";

defineProps<{ graph: Graph }>();
const BUBBLE =
  "flex-none max-w-[10rem] truncate text-10 leading-[0.875rem] px-5 border border-[var(--c)] rounded-8 bg-[color-mix(in_srgb,var(--c)_14%,var(--bg))]";
</script>

<template>
  <div class="flex-1 min-h-0 overflow-auto border border-border rounded-8" :aria-label="t('dialogs.timeline.graph')">
    <div v-for="row in graph.rows" :key="row.hash" class="flex items-center gap-5 h-row pr-8 overflow-x-clip">
      <GraphLanes class="flex-none" :row="row" />
      <span
        v-for="b in bubbles(row.refs)"
        :key="b.kind + b.text"
        :class="[BUBBLE, b.kind === 'head' && 'font-bold', b.kind === 'remote' && 'text-muted']"
        :style="{ '--c': b.kind === 'tag' ? 'var(--border)' : laneColor(row.col) }"
        :title="b.text"
      >
        {{ b.text }}
      </span>
      <span class="flex-1 min-w-0 truncate" :class="row.hash === WORK_TREE && 'italic text-muted'" :title="row.subject">
        {{ row.hash === WORK_TREE ? t("dialogs.timeline.kind.work") : row.subject }}
      </span>
      <span v-if="row.hash !== WORK_TREE" class="flex-none text-12 text-muted">{{ shortDateTime(row.time) }}</span>
    </div>
    <p v-if="graph.truncated" class="m-0 p-8 text-12 text-muted">{{ t("dialogs.timeline.truncated") }}</p>
  </div>
</template>
