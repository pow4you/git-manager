<script setup lang="ts">
// Element: while a folder from Explorer or Finder is dragged over the window, says that dropping
// adds it as a repository; dropping does. Stays away while a dialog is open, which may take the
// files itself.
import { onBeforeUnmount, onMounted } from "vue";
import { t } from "@/i18n";
import { useRepositoriesVM } from "@/viewmodels/repositories";

const repos = useRepositoriesVM();
let unlisten: (() => void) | null = null;

onMounted(async () => {
  try {
    unlisten = await repos.followDrops();
  } catch {
    // Not running in Tauri (the browser preview).
  }
});
onBeforeUnmount(() => unlisten?.());
</script>

<template>
  <div v-if="repos.folderOver" class="fixed inset-0 z-90 grid place-items-center bg-(--backdrop) text-fg text-16 font-semibold pointer-events-none">{{ t("app.folderDrop") }}</div>
</template>

