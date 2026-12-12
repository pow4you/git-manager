<script setup lang="ts">
// Box: the left-out column, a column per new branch, and the board's buttons.
import BoardSide from "./BoardSide.vue";
import BranchColumn from "./BranchColumn.vue";
import LeftOutColumn from "./LeftOutColumn.vue";
import { useResplit } from "./resplit";

const r = useResplit();
</script>

<template>
  <div class="board">
    <LeftOutColumn />
    <BranchColumn v-for="col in r.columns" :key="col.id" :column="col" />
    <BoardSide />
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
