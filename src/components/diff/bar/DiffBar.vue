<script setup lang="ts">
// Box: above the diff: the path (the tooltip names the old path of a renamed file), a tag when the
// file is in conflict or the commit is a merge (compared with its first parent), Open in the IDE,
// and Close for a file previewed below the graph.
import { XIcon } from "@lucide/vue";
import { useDiff } from "@/composables/useDiff";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import OpenFileButton from "./OpenFileButton.vue";
import PreviewToggle from "./PreviewToggle.vue";
import { useHistoryVM } from "@/viewmodels/history";

const diff = useDiff();
const history = useHistoryVM();

function close() {
  history.closeOnePreview(!!diff.source.file);
}
</script>

<template>
  <header class="@container/bar flex items-center gap-8 py-5 px-13 border-b border-border">
    <span
      class="flex-1 min-w-0 font-semibold truncate"
      :title="diff.source.commit?.oldPath ? `${diff.source.commit.oldPath} -> ${diff.path}` : diff.path"
      >{{ diff.path }}</span
    >
    <span v-if="diff.conflicted" class="inline-flex items-center px-5 rounded-[calc(var(--h-pill)/2)] text-10 leading-pill whitespace-nowrap align-middle">{{ t("diff.conflictTag") }}</span>
    <span v-if="diff.readonly && diff.firstParent" class="inline-flex items-center px-5 rounded-[calc(var(--h-pill)/2)] text-10 leading-pill whitespace-nowrap align-middle" :title="t('diff.mergeTagTitle')">{{ t("diff.mergeTag") }}</span>
    <PreviewToggle />
    <OpenFileButton />
    <Button v-if="diff.source.closable" icon class="p-5" :title="t('diff.close')" :aria-label="t('diff.closeLabel')" @click="close">
      <XIcon :size="14" aria-hidden="true" />
    </Button>
  </header>
</template>
