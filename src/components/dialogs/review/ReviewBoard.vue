<script setup lang="ts">
// Box: the changes left uncommitted, pinned at the left, then a lane per branch.
import OutColumn from "./OutColumn.vue";
import ReviewLane from "./ReviewLane.vue";
import { useReview } from "./review";

const r = useReview();
</script>

<template>
  <div class="board" @scroll="r.scrolled = ($event.target as HTMLElement).scrollLeft > 0">
    <OutColumn />
    <ReviewLane v-for="lane in r.shownLanes" :key="lane.id" :lane="lane" />
  </div>
</template>

<style scoped>
.board {
  flex: 1;
  min-height: 0;
  display: flex;
  gap: var(--s8);
  align-items: stretch;
  overflow-x: auto;
  padding: var(--s8) var(--s21) var(--s13);
}
</style>
