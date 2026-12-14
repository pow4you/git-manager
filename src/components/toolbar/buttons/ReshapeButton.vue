<script setup lang="ts">
// Element: opens Reshape for the checked-out branch.
import { ShuffleIcon } from "lucide-vue-next";
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";

const operations = useOperationsStore();
const repo = useRepoStore();
</script>

<template>
  <button
    :disabled="!repo.branchInfo?.head || repo.op?.kind !== 'none'"
    :title="t('toolbar.reshapeTitle')"
    @click="operations.reshape(null)"
  >
    <ShuffleIcon class="ico" :size="15" :stroke-width="1.75" aria-hidden="true" />
    {{ t("toolbar.reshape") }}
  </button>
</template>
