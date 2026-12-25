<script setup lang="ts">
// Box: the window. Toolbar and bars on top, the repository (or the welcome) below, and the layers
// that float over everything: drag ghost, folder drop, context menu and dialogs.
import { onBeforeUnmount, onMounted } from "vue";
import type { RepoEntry } from "@/gateway/repositories";
import { useAutoSync } from "./composables/useAutoSync";
import { useGoBack } from "./composables/useGoBack";
import { useSettingsDismiss } from "./composables/useSettingsDismiss";
import { useNoticesStore } from "./stores/notices";
import { useQueueVM } from "./viewmodels/queue";
import { useWorkVM } from "./viewmodels/work";
import { readyChime, warmUp } from "./chime";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import { useUiStore } from "./stores/ui";
import { appShortcuts } from "./menus/app";
import { growFromBar, shrinkToBar } from "./searchMotion";
import { useShortcuts } from "./shortcuts";
import DialogHost from "@/components/app/DialogHost.vue";
import FolderDropOverlay from "@/components/app/FolderDropOverlay.vue";
import ZoomIndicator from "@/components/app/ZoomIndicator.vue";
import MenuHost from "@/components/app/MenuHost.vue";
import Panes from "@/components/app/Panes.vue";
import SettingsView from "@/components/settings/SettingsView.vue";
import Welcome from "@/components/app/Welcome.vue";
import Banners from "@/components/banners/Banners.vue";
import WindowProgress from "@/components/progress/WindowProgress.vue";
import DragGhost from "@/components/app/DragGhost.vue";
import Toolbar from "@/components/toolbar/Toolbar.vue";
import SearchPalette from "@/components/search/SearchPalette.vue";
import { useAppVM } from "@/viewmodels/app";
import { useHistoryVM } from "@/viewmodels/history";
import { useBranchesVM } from "@/viewmodels/branches";

const notices = useNoticesStore();
const queue = useQueueVM();
const repos = useRepositoriesVM();
const app = useAppVM();
const ui = useUiStore();

useAutoSync();
const search = useHistoryVM().search;
useShortcuts({
  // Most run the same actions as the picker and search everything, with the same checks.
  ...appShortcuts(() => !!repos.current),
  branchPicker: () => repos.current && useBranchesVM().picker.toggle(),
  search: () => repos.current && search.toggle(),
  graphSearch: () => repos.current && useHistoryVM().graphSearch.show(),
});
useGoBack();
useSettingsDismiss();

let unlistenQueue: (() => void) | null = null;
let unlistenWork: (() => void) | null = null;
const work = useWorkVM();

// Start: settings and the repository list, then the repository open last (or the first).
onMounted(async () => {
  // Sound needs a click or a key first; any will do.
  for (const e of ["pointerdown", "keydown"]) window.addEventListener(e, readyChime, { once: true });
  unlistenWork = await work.listenForWork();
  unlistenQueue = await queue.listenForRuns();
  void queue.load();
  let first: RepoEntry | null = null;
  try {
    await app.loadSettings();
    warmUp();
    first = await repos.load();
  } catch (e) {
    notices.fail(e);
  }
  void app.feedback.checkCrashes();
  await repos.open(first);
  // After opening: switching repositories closes dialogs, the setup dialog among them.
  void app.updates.start();
});
onBeforeUnmount(() => {
  unlistenQueue?.();
  unlistenWork?.();
});
</script>

<template>
  <div class="flex flex-col h-full">
    <Toolbar />
    <Banners />
    <Panes v-if="repos.current" />
    <!-- Without a repository Settings still opens, full width, so a first start can set up. -->
    <SettingsView v-else-if="ui.view === 'settings'" class="flex-1 animate-fade-up" />
    <Welcome v-else />
    <WindowProgress />
    <DragGhost />
    <FolderDropOverlay />
    <ZoomIndicator />
    <Transition :css="false" @enter="growFromBar" @leave="shrinkToBar"><SearchPalette v-if="search.open" /></Transition>
    <MenuHost />
    <DialogHost />
  </div>
</template>

