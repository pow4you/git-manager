<script setup lang="ts">
// Element: reloads the repository and its GitHub data.
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";

const operations = useOperationsStore();
const repo = useRepoStore();
</script>

<template>
  <button :disabled="repo.loading" :title="t('toolbar.refreshTitle')" @click="operations.reload">
    {{ t("toolbar.refresh") }}
  </button>
</template>
