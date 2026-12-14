<script setup lang="ts">
// Element: reloads the repository and its GitHub data.
import { RotateCwIcon } from "lucide-vue-next";
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";

const operations = useOperationsStore();
const repo = useRepoStore();
</script>

<template>
  <button
    class="icon"
    :disabled="repo.loading"
    :title="t('toolbar.refreshTitle')"
    :aria-label="t('toolbar.refresh')"
    @click="operations.reload"
  >
    <RotateCwIcon :size="15" :stroke-width="1.75" aria-hidden="true" />
  </button>
</template>
