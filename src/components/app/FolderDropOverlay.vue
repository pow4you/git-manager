<script setup lang="ts">
// Element: while a folder from Explorer or Finder is dragged over the window, says that dropping
// adds it as a repository; dropping does.
import { onBeforeUnmount, onMounted, ref } from "vue";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { t } from "@/i18n";
import { useReposStore } from "@/stores/repos";

const repos = useReposStore();
const over = ref(false);
let unlisten: (() => void) | null = null;

onMounted(async () => {
  try {
    unlisten = await getCurrentWebview().onDragDropEvent((e) => {
      const p = e.payload;
      if (p.type === "enter" || p.type === "over") over.value = true;
      else if (p.type === "leave") over.value = false;
      else {
        over.value = false;
        void repos.addAndOpen(p.paths);
      }
    });
  } catch {
    // Not running in Tauri (the browser preview).
  }
});
onBeforeUnmount(() => unlisten?.());
</script>

<template>
  <div v-if="over" class="folder-drop">{{ t("app.folderDrop") }}</div>
</template>

<style scoped>
.folder-drop {
  position: fixed;
  inset: 0;
  z-index: 90;
  display: grid;
  place-items: center;
  background: var(--backdrop);
  color: var(--text);
  font-size: var(--fs-md);
  font-weight: 600;
  pointer-events: none;
}
</style>
