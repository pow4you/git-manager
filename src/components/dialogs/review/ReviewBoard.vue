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
  gap: 0.625rem;
  align-items: stretch;
  overflow-x: auto;
  padding: 0.5rem 1.25rem 0.75rem;
}
</style>
