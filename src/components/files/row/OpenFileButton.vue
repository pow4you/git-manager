<script setup lang="ts">
// Element: opens the current version of the file in the IDE. Disabled for a deleted file.
import { SquareArrowOutUpRightIcon } from "lucide-vue-next";
import type { TreeFile } from "@/fileTree";
import { t } from "@/i18n";
import { useSettingsStore } from "@/stores/settings";
import { useTree } from "../treeContext";

const props = defineProps<{ file: TreeFile }>();
const settings = useSettingsStore();
const tree = useTree();
</script>

<template>
  <button
    class="open-btn"
    :disabled="props.file.noOpen"
    :title="props.file.noOpen ? t('files.deleted') : t('files.openTitle', { ide: settings.ideName })"
    :aria-label="t('files.openLabel', { path: props.file.path, ide: settings.ideName })"
    @click.stop="tree.open(props.file.path)"
  >
    <SquareArrowOutUpRightIcon :size="13" aria-hidden="true" />
  </button>
</template>

<style scoped>
.open-btn {
  flex: none;
  width: 1.5rem;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: 1.25rem;
  padding: 0;
  border-color: transparent;
  background: transparent;
  color: var(--text-muted);
}

.open-btn:hover:not(:disabled) {
  color: var(--accent);
  border-color: var(--border);
}
</style>
