<script setup lang="ts">
// Box: the window. Toolbar and bars on top, the repository (or the welcome) below, and the layers
// that float over everything: drag ghost, folder drop, context menu and dialogs.
import { onBeforeUnmount, onMounted } from "vue";
import type { RepoEntry } from "@/gateway/repositories";
import { useAutoSync } from "./composables/useAutoSync";
import { useSettingsDismiss } from "./composables/useSettingsDismiss";
import { useFeedbackStore } from "./stores/feedback";
import { useNoticesStore } from "./stores/notices";
import { useQueueVM } from "./viewmodels/queue";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { useSettingsStore } from "./stores/settings";
import { useUiStore } from "./stores/ui";
import { useUpdatesStore } from "./stores/updates";
import { usePickerStore } from "./stores/picker";
import { useSearchStore } from "./stores/search";
import { useGraphSearchStore } from "./stores/graphSearch";
import { appShortcuts } from "./menus/app";
import { useShortcuts } from "./shortcuts";
import DialogHost from "@/components/app/DialogHost.vue";
import FolderDropOverlay from "@/components/app/FolderDropOverlay.vue";
import ZoomIndicator from "@/components/app/ZoomIndicator.vue";
import MenuHost from "@/components/app/MenuHost.vue";
import Panes from "@/components/app/Panes.vue";
import SettingsView from "@/components/settings/SettingsView.vue";
import Welcome from "@/components/app/Welcome.vue";
import Banners from "@/components/banners/Banners.vue";
import DragGhost from "@/components/app/DragGhost.vue";
import Toolbar from "@/components/toolbar/Toolbar.vue";
import SearchPalette from "@/components/search/SearchPalette.vue";

const notices = useNoticesStore();
const queue = useQueueVM();
const repos = useRepositoriesVM();
const settings = useSettingsStore();
const ui = useUiStore();

useAutoSync();
const search = useSearchStore();
useShortcuts({
  // Most run the same actions as the picker and search everything, with the same checks.
  ...appShortcuts(() => !!repos.current),
  branchPicker: () => repos.current && usePickerStore().toggle(),
  search: () => repos.current && search.toggle(),
  graphSearch: () => repos.current && useGraphSearchStore().show(),
});
useSettingsDismiss();

let unlistenQueue: (() => void) | null = null;

// Start: settings and the repository list, then the repository open last (or the first).
onMounted(async () => {
  unlistenQueue = await queue.listenForRuns();
  void queue.load();
  let first: RepoEntry | null = null;
  try {
    await settings.load();
    first = await repos.load();
  } catch (e) {
    notices.fail(e);
  }
  void useFeedbackStore().checkCrashes();
  await repos.open(first);
  // After opening: switching repositories closes dialogs, the setup dialog among them.
  void useUpdatesStore().start();
});
onBeforeUnmount(() => unlistenQueue?.());
</script>

<template>
  <div class="flex flex-col h-full">
    <Toolbar />
    <Banners />
    <Panes v-if="repos.current" />
    <!-- Without a repository Settings still opens, full width, so a first start can set up. -->
    <SettingsView v-else-if="ui.view === 'settings'" class="flex-1 animate-fade-up" />
    <Welcome v-else />
    <DragGhost />
    <FolderDropOverlay />
    <ZoomIndicator />
    <SearchPalette v-if="search.open" />
    <MenuHost />
    <DialogHost />
  </div>
</template>

