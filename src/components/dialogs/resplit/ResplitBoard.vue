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
  gap: var(--s8);
  align-items: stretch;
  overflow-x: auto;
  padding: var(--s8) var(--s21) var(--s13);
}
</style>
