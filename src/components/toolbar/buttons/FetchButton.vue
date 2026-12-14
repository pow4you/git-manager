<script setup lang="ts">
// Element: fetches all remotes.
import { CloudDownloadIcon } from "lucide-vue-next";
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";

const operations = useOperationsStore();
const repo = useRepoStore();
</script>

<template>
  <button :disabled="repo.fetching" title="git fetch --all --prune" @click="operations.fetch">
    <CloudDownloadIcon class="ico" :size="15" :stroke-width="1.75" aria-hidden="true" />
    {{ repo.fetching ? t("toolbar.fetching") : t("toolbar.fetch") }}
  </button>
</template>
