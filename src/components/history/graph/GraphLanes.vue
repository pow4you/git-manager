<script setup lang="ts">
// Element: the lanes of one graph row, Fork-style: thin lines with square bends, a small dot for
// a commit, a ring for a merge, a small box for a stash with a dotted line down to its base.
// Turning lines are drawn first so the dots sit on top. The work tree row is dashed with a dashed
// ring. The row is only as wide as its own lanes, so the message follows right after them.
import { computed } from "vue";
import type { Row } from "@/api";
import { WORK_TREE } from "@/api";
import { BLEED, laneColor, lanesWidth, laneX, ROW, segmentPath } from "./geometry";

const props = defineProps<{ row: Row }>();

const isWorkTree = computed(() => props.row.hash === WORK_TREE);
const isMerge = computed(() => props.row.parents.length > 1 && !props.row.stash);
/** Bends first, then straight lines, so a straight lane is never hidden under a turn. */
const lines = computed(() => {
  const r = props.row;
  const all = [
    ...r.top.map((s) => ({ s, half: "top" as const, color: laneColor(s[0]), dotted: r.dottedTop.includes(s[0]) })),
    ...r.bottom.map((s) => ({
      s,
      half: "bottom" as const,
      color: laneColor(s[1]),
      dotted: r.dottedBottom.includes(s[1]) || (isWorkTree.value && s[0] === r.col),
    })),
  ];
  return [...all.filter((l) => l.s[0] !== l.s[1]), ...all.filter((l) => l.s[0] === l.s[1])];
});
const x = computed(() => laneX(props.row.col));
const color = computed(() => laneColor(props.row.col));
</script>

<template>
  <svg
    class="lanes"
    :width="lanesWidth(row)"
    :height="ROW + 2 * BLEED"
    :viewBox="`0 ${-BLEED} ${lanesWidth(row)} ${ROW + 2 * BLEED}`"
  >
    <path
      v-for="(l, i) in lines"
      :key="i"
      :d="segmentPath(l.s, l.half)"
      :stroke="l.color"
      :stroke-dasharray="l.dotted ? '2 3' : undefined"
    />
    <circle
      v-if="isWorkTree"
      :cx="x"
      :cy="ROW / 2"
      r="4"
      fill="var(--bg)"
      :stroke="color"
      stroke-width="1.5"
      stroke-dasharray="2.4 1.6"
    />
    <g v-else-if="row.stash" :stroke="color" stroke-width="1.5" fill="var(--bg)">
      <rect :x="x - 4.5" :y="ROW / 2 - 3" width="9" height="7" rx="1" />
      <path :d="`M${x - 5.5} ${ROW / 2 - 3}h11`" />
    </g>
    <circle v-else-if="isMerge" :cx="x" :cy="ROW / 2" r="3.5" fill="var(--bg)" :stroke="color" stroke-width="2" />
    <circle v-else :cx="x" :cy="ROW / 2" r="3.25" :fill="color" />
  </svg>
</template>

<style scoped>
/* One pixel taller than the row at each end (BLEED), so lanes overlap the rows next to them. */
.lanes {
  flex: none;
  margin: -1px 0;
}

.lanes path {
  fill: none;
  stroke-width: 2;
  stroke-linecap: round;
}

.lanes g path {
  stroke-width: 1.5;
}
</style>
