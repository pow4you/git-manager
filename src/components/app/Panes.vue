<script setup lang="ts">
// Box: the main area while a repository is open: the sidebar, and the view chosen in it
// (Changes, History, Queue), the Git log or Settings. History can hide its detail column.
import { useReposStore } from "@/stores/repos";
import { useUiStore } from "@/stores/ui";
import ChangesView from "@/components/changes/ChangesView.vue";
import GitLogView from "@/components/gitlog/GitLogView.vue";
import HistoryView from "@/components/history/HistoryView.vue";
import QueueView from "@/components/queue/QueueView.vue";
import SettingsView from "@/components/settings/SettingsView.vue";
import BranchSidebar from "@/components/sidebar/BranchSidebar.vue";

const repos = useReposStore();
const ui = useUiStore();
</script>

<template>
  <main v-if="repos.current" class="panes" :class="{ 'no-detail': ui.view === 'history' && ui.detailHidden }">
    <BranchSidebar />
    <SettingsView v-if="ui.view === 'settings'" class="span-2 view-enter" />
    <QueueView v-if="ui.view === 'queue'" class="span-2 view-enter" />
    <ChangesView v-if="ui.view === 'changes'" class="span-2 view-enter" />
    <GitLogView v-if="ui.view === 'log'" class="span-2 view-enter" />
    <HistoryView v-if="ui.view === 'history'" />
  </main>
</template>

<style scoped>
.panes {
  flex: 1;
  min-height: 0;
  display: grid;
  /* sidebar : detail : graph = 1 : φ : φ³ (see --sidebar-width and --detail-width) */
  grid-template-columns: var(--sidebar-width) minmax(0, 1fr) var(--detail-width);
}

.panes.no-detail {
  grid-template-columns: var(--sidebar-width) minmax(0, 1fr);
}

.span-2 {
  grid-column: span 2;
}
</style>
