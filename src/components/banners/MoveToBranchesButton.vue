<script setup lang="ts">
// Element: opens Resplit with the stray commits grouped into branches.
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";

const operations = useOperationsStore();
</script>

<template>
  <button class="primary" :title="t('banners.moveToBranchesTitle')" @click="operations.moveStrayCommits">
    {{ t("banners.moveToBranches") }}
  </button>
</template>
