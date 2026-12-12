<script setup lang="ts">
// Element: the lanes of one graph row: lines in from above, out below, and the commit's dot.
// The work tree row is dashed with a hollow dot; a merge commit has a hollow dot. In a wide graph
// the row is only as wide as its own lanes, so its subject follows right after them.
import type { Row } from "@/api";
import { WORK_TREE } from "@/api";
import { useRepoStore } from "@/stores/repo";
import { laneColor, lanesWidth, laneX, ROW, segmentPath } from "./geometry";

defineProps<{ row: Row }>();
const repo = useRepoStore();
</script>

<template>
  <svg class="lanes" :width="lanesWidth(row, repo.graph?.maxCols ?? 1)" :height="ROW">
    <path v-for="(s, i) in row.top" :key="'t' + i" :d="segmentPath(s, 0, ROW / 2)" :stroke="laneColor(s[0])" />
    <path
      v-for="(s, i) in row.bottom"
      :key="'b' + i"
      :d="segmentPath(s, ROW / 2, ROW)"
      :stroke="laneColor(s[1])"
      :stroke-dasharray="row.hash === WORK_TREE ? '3 3' : undefined"
    />
    <circle
      v-if="row.hash === WORK_TREE"
      :cx="laneX(row.col)"
      :cy="ROW / 2"
      r="4.5"
      fill="var(--bg)"
      :stroke="laneColor(row.col)"
      stroke-width="1.5"
      stroke-dasharray="2.4 1.6"
    />
    <circle
      v-else
      :cx="laneX(row.col)"
      :cy="ROW / 2"
      :r="row.parents.length > 1 ? 3 : 4"
      :fill="row.parents.length > 1 ? 'var(--bg)' : laneColor(row.col)"
      :stroke="laneColor(row.col)"
      stroke-width="2"
    />
  </svg>
</template>

<style scoped>
.lanes {
  flex: none;
}

.lanes path {
  fill: none;
  stroke-width: 2;
}
</style>
