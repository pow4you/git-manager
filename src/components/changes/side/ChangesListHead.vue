<script setup lang="ts">
// Box: above the file list: a box that stages every change (or unstages all of them once all are
// staged; half ticked while some are), how many files changed, and Suggest stage, which stages just
// what belongs in the next commit and suggests its message.
import { ListChecksIcon } from "lucide-vue-next";
import { t } from "@/i18n";
import { useChangesStore } from "@/stores/changes";
import { useRepoStore } from "@/stores/repo";
import Button from "@/components/ui/Button.vue";

const changes = useChangesStore();
const repo = useRepoStore();
</script>

<template>
  <header class="flex items-center gap-8 py-8 px-13 border-b border-border font-semibold">
    <input
      type="checkbox"
      :checked="changes.allState === 'all'"
      :indeterminate="changes.allState === 'partial'"
      :disabled="changes.busy || !repo.files.length"
      :title="changes.allState === 'all' ? t('changes.unstageAll') : t('changes.stageAll')"
      @change="changes.toggleAll"
    />
    <span>{{ t("changes.changedFiles", repo.files.length) }}</span>
    <Button
      class="ml-auto py-px px-8 text-12 font-normal"
      :disabled="changes.busy || !repo.files.length"
      :title="t('changes.suggestStageTitle')"
      @click="changes.suggestStage"
    >
      <ListChecksIcon :size="14" /> {{ t("changes.suggestStage") }}
    </Button>
  </header>
</template>
