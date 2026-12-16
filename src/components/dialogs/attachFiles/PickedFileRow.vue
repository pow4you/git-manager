<script setup lang="ts">
// Element: one picked file: its type icon, name, size, a mark when it is older than the tag's
// commit, and a button that takes it off the list.
import { computed } from "vue";
import { XIcon } from "lucide-vue-next";
import { formatSize } from "@/cloneOptions";
import { t } from "@/i18n";
import FileIcon from "@/components/files/row/FileIcon.vue";
import RowName from "@/components/ui/RowName.vue";
import { useFilesForm } from "./files";

const props = defineProps<{ path: string; disabled?: boolean }>();
const f = useFilesForm();

const name = computed(() => props.path.split(/[\\/]/).pop() ?? props.path);
const info = computed(() => f.check?.files.find((x) => x.path === props.path) ?? null);
</script>

<template>
  <li class="picked" :title="path">
    <FileIcon :path="name" />
    <RowName>{{ name }}</RowName>
    <span v-if="info?.older" class="older">{{ t("dialogs.attachFiles.olderMark") }}</span>
    <span class="size muted">{{ info ? formatSize(info.size) : "" }}</span>
    <button type="button" class="remove" :disabled="disabled" :title="t('dialogs.attachFiles.remove')" @click="f.remove(path)">
      <XIcon :size="14" />
    </button>
  </li>
</template>

<style scoped>
.picked {
  display: flex;
  align-items: center;
  gap: var(--s5);
  min-height: var(--row-height);
  padding: 0 var(--s5) 0 var(--s8);
}

.picked + .picked {
  border-top: 1px solid var(--border);
}

.older {
  flex: none;
  font-size: var(--fs-xs);
  color: var(--warn);
}

.size {
  flex: none;
  font-size: var(--fs-xs);
  font-variant-numeric: tabular-nums;
}

.remove {
  display: inline-flex;
  padding: var(--s3);
  border: none;
  background: none;
  color: var(--text-muted);
}

.remove:hover:not(:disabled) {
  color: var(--text);
}
</style>
