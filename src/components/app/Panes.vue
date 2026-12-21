<script setup lang="ts">
// Box: the main area while a repository is open: the sidebar, and the view chosen in it
// (Changes, History, Queue), the Git log or Settings. History can hide its detail column.
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { useUiStore } from "@/stores/ui";
import ChangesView from "@/components/changes/ChangesView.vue";
import GitLogView from "@/components/gitlog/GitLogView.vue";
import HistoryView from "@/components/history/HistoryView.vue";
import QueueView from "@/components/queue/QueueView.vue";
import SettingsView from "@/components/settings/SettingsView.vue";
import BranchSidebar from "@/components/sidebar/BranchSidebar.vue";

const repos = useRepositoriesVM();
const ui = useUiStore();
</script>

<template>
  <main
    v-if="repos.current"
    class="flex-1 min-h-0 grid"
    :class="
      ui.view === 'history' && ui.detailHidden
        ? 'grid-cols-[var(--sidebar-width)_minmax(0,1fr)]'
        : 'grid-cols-[var(--sidebar-width)_minmax(0,1fr)_var(--detail-width)]'
    "
  >
    <!-- sidebar : detail : graph = 1 : φ : φ³ (see --sidebar-width and --detail-width) -->
    <BranchSidebar />
    <SettingsView v-if="ui.view === 'settings'" class="col-span-2 animate-fade-up" />
    <QueueView v-if="ui.view === 'queue'" class="col-span-2 animate-fade-up" />
    <ChangesView v-if="ui.view === 'changes'" class="col-span-2 animate-fade-up" />
    <GitLogView v-if="ui.view === 'log'" class="col-span-2 animate-fade-up" />
    <HistoryView v-if="ui.view === 'history'" />
  </main>
</template>

