<script setup lang="ts">
// Box: the History view, two columns of the main grid: the graph with its preview, and the detail
// of what is selected (the uncommitted changes or a commit).
import { WORK_TREE } from "@/api";
import { useHistoryStore } from "@/stores/history";
import CommitDetail from "./detail/CommitDetail.vue";
import HistoryMain from "./HistoryMain.vue";
import WorkTreeDetail from "./worktree/WorkTreeDetail.vue";

const history = useHistoryStore();
</script>

<template>
  <HistoryMain class="view-enter" />
  <WorkTreeDetail v-if="history.selected === WORK_TREE" />
  <CommitDetail v-else />
</template>
