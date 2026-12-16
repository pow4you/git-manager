<script setup lang="ts">
// Box: the window. Toolbar and bars on top, the repository (or the welcome) below, and the layers
// that float over everything: drag ghost, folder drop, context menu and dialogs.
import { onBeforeUnmount, onMounted } from "vue";
import type { RepoEntry } from "./api";
import { useAutoSync } from "./composables/useAutoSync";
import { useSettingsDismiss } from "./composables/useSettingsDismiss";
import { useFeedbackStore } from "./stores/feedback";
import { useNoticesStore } from "./stores/notices";
import { useQueueStore } from "./stores/queue";
import { useReposStore } from "./stores/repos";
import { useSettingsStore } from "./stores/settings";
import { usePickerStore } from "./stores/picker";
import { useSearchStore } from "./stores/search";
import { useGraphSearchStore } from "./stores/graphSearch";
import { appShortcuts } from "./menus/app";
import { useShortcuts } from "./shortcuts";
import DialogHost from "@/components/app/DialogHost.vue";
import FolderDropOverlay from "@/components/app/FolderDropOverlay.vue";
import MenuHost from "@/components/app/MenuHost.vue";
import Panes from "@/components/app/Panes.vue";
import Welcome from "@/components/app/Welcome.vue";
import Banners from "@/components/banners/Banners.vue";
import DragGhost from "@/components/app/DragGhost.vue";
import Toolbar from "@/components/toolbar/Toolbar.vue";
import SearchPalette from "@/components/search/SearchPalette.vue";

const notices = useNoticesStore();
const queue = useQueueStore();
const repos = useReposStore();
const settings = useSettingsStore();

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
});
onBeforeUnmount(() => unlistenQueue?.());
</script>

<template>
  <div class="flex flex-col h-full">
    <Toolbar />
    <Banners />
    <Panes v-if="repos.current" />
    <Welcome v-else />
    <DragGhost />
    <FolderDropOverlay />
    <SearchPalette v-if="search.open" />
    <MenuHost />
    <DialogHost />
  </div>
</template>

