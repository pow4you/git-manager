<script setup lang="ts">
// Element: one picked file: its type icon, name, size, a mark when it is older than the tag's
// commit, and a button that takes it off the list.
import { computed } from "vue";
import { XIcon } from "lucide-vue-next";
import { formatSize } from "@/cloneOptions";
import { t } from "@/i18n";
import FileIcon from "@/components/files/row/FileIcon.vue";
import Button from "@/components/ui/Button.vue";
import RowName from "@/components/ui/RowName.vue";
import { useFilesForm } from "./files";

const props = defineProps<{ path: string; disabled?: boolean }>();
const f = useFilesForm();

const name = computed(() => props.path.split(/[\\/]/).pop() ?? props.path);
const info = computed(() => f.check?.files.find((x) => x.path === props.path) ?? null);
</script>

<template>
  <li class="flex items-center gap-5 min-h-row py-0 pr-5 pl-8 [&+&]:border-t [&+&]:border-border" :title="path">
    <FileIcon :path="name" />
    <RowName>{{ name }}</RowName>
    <span v-if="info?.older" class="older flex-none text-10 text-warn">{{ t("dialogs.attachFiles.olderMark") }}</span>
    <span class="flex-none text-10 text-muted tabular-nums">{{ info ? formatSize(info.size) : "" }}</span>
    <Button
      variant="quiet"
      icon
      type="button"
      class="p-3 border-0 text-muted hover:enabled:bg-transparent hover:enabled:text-fg"
      :disabled="disabled"
      :title="t('dialogs.attachFiles.remove')"
      @click="f.remove(path)"
    >
      <XIcon :size="14" />
    </Button>
  </li>
</template>
