<script setup lang="ts">
// Element: opens Reshape for the checked-out branch.
import { ShuffleIcon } from "lucide-vue-next";
import ToolbarButton from "../ToolbarButton.vue";
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";

const operations = useOperationsStore();
const repo = useRepoStore();
</script>

<template>
  <ToolbarButton
    :icon="ShuffleIcon"
    :label="t('toolbar.reshape')"
    collapse
    :disabled="!repo.branchInfo?.head || repo.op?.kind !== 'none'"
    :title="t('toolbar.reshapeTitle')"
    @click="operations.reshape(null)"
  />
</template>
