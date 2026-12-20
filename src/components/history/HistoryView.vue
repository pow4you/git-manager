<script setup lang="ts">
// Box: the History view, two columns of the main grid: the graph with its preview, and the detail
// of what is selected (the uncommitted changes or a commit), unless the detail is hidden (Ctrl+J).
import { WORK_TREE } from "@/viewmodels/history";
import { useUiStore } from "@/stores/ui";
import CommitDetail from "./detail/CommitDetail.vue";
import HistoryMain from "./HistoryMain.vue";
import WorkTreeDetail from "./worktree/WorkTreeDetail.vue";
import { useHistoryVM } from "@/viewmodels/history";

const history = useHistoryVM();
const ui = useUiStore();
</script>

<template>
  <HistoryMain class="animate-fade-up" />
  <template v-if="!ui.detailHidden">
    <WorkTreeDetail v-if="history.selected === WORK_TREE" />
    <CommitDetail v-else />
  </template>
</template>
