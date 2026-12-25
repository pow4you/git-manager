<script setup lang="ts">
// Box: above the file list: a box that stages every change (or unstages all of them once all are
// staged; half ticked while some are), how many files changed, and Suggest stage, which stages just
// what belongs in the next commit; Discard all lists what would go first.
import { ListChecksIcon, Trash2Icon } from "@lucide/vue";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import { useChangesVM } from "@/viewmodels/changes";
import { useRewriteVM } from "@/viewmodels/rewrite";
import { useSyncVM } from "@/viewmodels/sync";

const changes = useChangesVM();
const sync = useSyncVM();
const rewrite = useRewriteVM();
</script>

<template>
  <header class="@container/head flex items-center gap-8 py-8 px-13 border-b border-border font-semibold">
    <input
      type="checkbox"
      :checked="changes.allState === 'all'"
      :indeterminate="changes.allState === 'partial'"
      :disabled="changes.busy || !sync.files.length"
      :title="changes.allState === 'all' ? t('changes.unstageAll') : t('changes.stageAll')"
      @change="changes.toggleAll"
    />
    <span class="min-w-0 truncate">{{ t("changes.changedFiles", sync.files.length) }}</span>
    <Button
      class="ml-auto py-px px-8 text-12 font-normal"
      :disabled="changes.busy || !sync.files.length"
      :title="t('changes.suggestStageTitle')"
      :aria-label="t('changes.suggestStage')"
      @click="changes.suggestStage"
    >
      <ListChecksIcon class="flex-none" :size="14" aria-hidden="true" />
      <span class="@max-[23em]/head:hidden">{{ t("changes.suggestStage") }}</span>
    </Button>
    <Button
      variant="quiet"
      icon
      :disabled="changes.busy || rewrite.opBlocked || !sync.files.length"
      :title="t('changes.discardAllTitle')"
      :aria-label="t('changes.discardAll')"
      @click="changes.askDiscard()"
    >
      <Trash2Icon :size="14" aria-hidden="true" />
    </Button>
  </header>
</template>
