<script setup lang="ts">
// Element: fetches all remotes.
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";

const operations = useOperationsStore();
const repo = useRepoStore();
</script>

<template>
  <button :disabled="repo.fetching" title="git fetch --all --prune" @click="operations.fetch">
    {{ repo.fetching ? t("toolbar.fetching") : t("toolbar.fetch") }}
  </button>
</template>
