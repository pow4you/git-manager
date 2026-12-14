<script setup lang="ts">
// Element: stages just what belongs in the next commit and suggests its message.
import { ListChecksIcon } from "lucide-vue-next";
import { t } from "@/i18n";
import { useChangesStore } from "@/stores/changes";
import { useRepoStore } from "@/stores/repo";

const changes = useChangesStore();
const repo = useRepoStore();
</script>

<template>
  <button
    class="head-btn"
    :disabled="changes.busy || !repo.files.length"
    :title="t('changes.suggestStageTitle')"
    @click="changes.suggestStage"
  >
    <ListChecksIcon :size="14" /> {{ t("changes.suggestStage") }}
  </button>
</template>

<style scoped>
.head-btn {
  display: inline-flex;
  align-items: center;
  gap: var(--s5);
  padding: 0.0625rem var(--s8);
  font-size: var(--fs-sm);
  font-weight: 400;
  white-space: nowrap;
}
</style>
