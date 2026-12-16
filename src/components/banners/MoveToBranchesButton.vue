<script setup lang="ts">
// Element: opens Resplit with the stray commits grouped into branches.
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import Button from "@/components/ui/Button.vue";

const operations = useOperationsStore();
</script>

<template>
  <Button variant="primary" :title="t('banners.moveToBranchesTitle')" @click="operations.moveStrayCommits">
    {{ t("banners.moveToBranches") }}
  </Button>
</template>
