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
    class="open-btn quiet icon"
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
  width: 1.25rem;
  height: 1.25rem;
  color: var(--text-muted);
}

.open-btn:hover:not(:disabled) {
  color: var(--accent);
}
</style>
