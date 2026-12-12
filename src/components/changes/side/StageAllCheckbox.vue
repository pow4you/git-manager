<script setup lang="ts">
// Element: stages every change, or unstages all of them once all are staged; half ticked while
// some are.
import { t } from "@/i18n";
import { useChangesStore } from "@/stores/changes";
import { useRepoStore } from "@/stores/repo";

const changes = useChangesStore();
const repo = useRepoStore();
</script>

<template>
  <input
    type="checkbox"
    :checked="changes.allState === 'all'"
    :indeterminate="changes.allState === 'partial'"
    :disabled="changes.busy || !repo.files.length"
    :title="changes.allState === 'all' ? t('changes.unstageAll') : t('changes.stageAll')"
    @change="changes.toggleAll"
  />
</template>
