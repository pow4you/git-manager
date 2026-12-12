<script setup lang="ts">
// Element: after an operation that can be undone: puts the branches back.
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";

const operations = useOperationsStore();
const repo = useRepoStore();
</script>

<template>
  <button
    v-if="repo.op?.undo"
    :disabled="operations.busy"
    :title="t('toolbar.undoTitle', { what: repo.op.undo })"
    @click="operations.undo"
  >
    {{ t("toolbar.undo") }}
  </button>
</template>
