<script setup lang="ts">
// Box: above the diff: the path (the tooltip names the old path of a renamed file), a tag when the
// file is in conflict or the commit is a merge (compared with its first parent), Open in the IDE,
// and Close for a file previewed below the graph.
import { XIcon } from "lucide-vue-next";
import { useDiff } from "@/composables/useDiff";
import { t } from "@/i18n";
import { useHistoryStore } from "@/stores/history";
import Button from "@/components/ui/Button.vue";
import OpenFileButton from "./OpenFileButton.vue";

const diff = useDiff();
const history = useHistoryStore();

function close() {
  if (diff.source.file) history.workTreePreview = null;
  else history.preview = null;
}
</script>

<template>
  <header class="flex items-center gap-8 py-5 px-13 border-b border-border">
    <span
      class="flex-1 min-w-0 font-semibold truncate"
      :title="diff.source.commit?.oldPath ? `${diff.source.commit.oldPath} -> ${diff.path}` : diff.path"
      >{{ diff.path }}</span
    >
    <span v-if="diff.conflicted" class="inline-flex items-center px-5 rounded-[calc(var(--h-pill)/2)] text-10 leading-pill whitespace-nowrap align-middle">{{ t("diff.conflictTag") }}</span>
    <span v-if="diff.readonly && diff.firstParent" class="inline-flex items-center px-5 rounded-[calc(var(--h-pill)/2)] text-10 leading-pill whitespace-nowrap align-middle" :title="t('diff.mergeTagTitle')">{{ t("diff.mergeTag") }}</span>
    <OpenFileButton />
    <Button v-if="diff.source.closable" icon class="p-5" :title="t('diff.close')" :aria-label="t('diff.closeLabel')" @click="close">
      <XIcon :size="14" aria-hidden="true" />
    </Button>
  </header>
</template>
