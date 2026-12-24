<script setup lang="ts">
// Element: the lanes of one graph row, Fork-style: thin lines with square bends, a small dot for
// a commit, a ring for a merge, a small box for a stash with a dotted line down to its base.
// Turning lines are drawn first so the dots sit on top. The work tree row and those of other
// worktrees are dashed with a dashed ring. The row is only as wide as its own lanes, so the message follows right after them. A
// commit where a shallow clone's history stops gets a dashed stub below its dot. The svg is a pixel
// taller than the row at each end (BLEED), so lanes overlap the rows next to them; straight runs
// snap to whole device pixels, so rows join without seams or darker overlaps. With colour-blind-safe
// lanes each lane also has a shape of its own for its dots, hollow for a merge.
import { computed } from "vue";
import type { Row } from "@/api";
import { WORK_TREE } from "@/viewmodels/history";
import { display } from "@/display";
import { BLEED, dotPath, laneColor, lanesWidth, laneX, rowPx, segmentPaths } from "./geometry";

const props = defineProps<{ row: Row }>();

const isWorkTree = computed(() => props.row.hash === WORK_TREE || !!props.row.worktree);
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
  const ordered = [...all.filter((l) => l.s[0] !== l.s[1]), ...all.filter((l) => l.s[0] === l.s[1])];
  return ordered.map((l) => ({ ...l, p: segmentPaths(l.s, l.half) }));
});
const x = computed(() => laneX(props.row.col));
const color = computed(() => laneColor(props.row.col));
const shaped = computed(() => display.laneColors === "safe");
const at = computed(() => `translate(${x.value} ${rowPx.value / 2})`);
</script>

<template>
  <svg
    class="-my-px"
    :width="lanesWidth(row)"
    :height="rowPx + 2 * BLEED"
    aria-hidden="true"
    preserveAspectRatio="xMinYMid slice"
    :viewBox="`0 ${-BLEED} ${lanesWidth(row)} ${rowPx + 2 * BLEED}`"
  >
    <g
      v-for="(l, i) in lines"
      :key="i"
      :stroke="l.color"
      :stroke-dasharray="l.dotted ? '2 3' : undefined"
    >
      <path :d="l.p.straight" fill="none" stroke-width="2" shape-rendering="crispEdges" />
      <path v-if="l.p.turn" :d="l.p.turn" fill="none" stroke-width="2" stroke-linecap="round" />
    </g>
    <path
      v-if="row.shallow"
      :d="segmentPaths([row.col, row.col], 'bottom').straight"
      fill="none"
      stroke-width="2"
      shape-rendering="crispEdges"
      :stroke="color"
      stroke-dasharray="2 3"
    />
    <circle
      v-if="isWorkTree"
      :cx="x"
      :cy="rowPx / 2"
      r="4"
      fill="var(--bg)"
      :stroke="color"
      stroke-width="1.5"
      stroke-dasharray="2.4 1.6"
    />
    <g v-else-if="row.stash" :stroke="color" stroke-width="1.5" fill="var(--bg)">
      <rect :x="x - 4.5" :y="rowPx / 2 - 3" width="9" height="7" rx="1" />
      <path :d="`M${x - 5.5} ${rowPx / 2 - 3}h11`" fill="none" stroke-linecap="round" />
    </g>
    <path v-else-if="isMerge" class="dot" :transform="at" :d="dotPath(row.col, 3.5, shaped)" fill="var(--bg)" :stroke="color" stroke-width="2" />
    <path v-else class="dot" :transform="at" :d="dotPath(row.col, shaped ? 4 : 3.25, shaped)" :fill="color" />
  </svg>
</template>
