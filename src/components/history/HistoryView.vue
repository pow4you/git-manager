<script setup lang="ts">
// Box: the History view, two columns of the main grid: the graph with its preview, and the detail
// of what is selected (the uncommitted changes, here or in another worktree, or a commit), unless the detail is hidden (Ctrl+J).
import { WORK_TREE } from "@/viewmodels/history";
import { useUiStore } from "@/stores/ui";
import { computed } from "vue";
import CommitDetail from "./detail/CommitDetail.vue";
import HistoryMain from "./HistoryMain.vue";
import OtherWorktreeDetail from "./worktree/OtherWorktreeDetail.vue";
import WorkTreeDetail from "./worktree/WorkTreeDetail.vue";
import { useHistoryVM } from "@/viewmodels/history";

const history = useHistoryVM();
const ui = useUiStore();
/** The other worktree whose row is selected, if any. */
const other = computed(() => history.graph?.rows.find((r) => r.worktree && r.hash === history.selected)?.worktree ?? null);
</script>

<template>
  <HistoryMain class="animate-fade-up" />
  <template v-if="!ui.detailHidden">
    <WorkTreeDetail v-if="history.selected === WORK_TREE" />
    <OtherWorktreeDetail v-else-if="other" :worktree="other" />
    <CommitDetail v-else />
  </template>
</template>
