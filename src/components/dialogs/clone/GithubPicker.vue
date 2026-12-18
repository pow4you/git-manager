<script setup lang="ts">
// Box: the signed-in accounts' repositories, searchable: those that match (at most 200), or
// loading, or none; and what went wrong listing them.
import { shownError } from "@/api";
import { t } from "@/i18n";
import DialogInput from "../shared/DialogInput.vue";
import { useClone } from "./clone";
import RepoOption from "./RepoOption.vue";

const c = useClone();
</script>

<template>
  <DialogInput v-model="c.query" class="w-full box-border mb-5" :placeholder="t('dialogs.clone.search')" :disabled="c.busy" spellcheck="false" />
  <div class="h-[13.75rem] overflow-auto mb-8 border border-border rounded-8" role="listbox">
    <div v-if="c.loading" class="p-8 text-muted">{{ t("dialogs.clone.loading", { accounts: c.accounts.join(", ") }) }}</div>
    <template v-else>
      <RepoOption v-for="r in c.filtered" :key="r.fullName" :repo="r" />
      <div v-if="!c.filtered.length" class="p-8 text-muted">{{ c.query ? t("dialogs.clone.noMatch") : t("dialogs.clone.noRepos") }}</div>
    </template>
  </div>
  <p v-for="e in c.listErrors" :key="e" class="text-12 text-danger">{{ shownError(e) }}</p>
</template>
