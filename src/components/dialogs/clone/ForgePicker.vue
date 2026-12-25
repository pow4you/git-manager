<script setup lang="ts">
// Box: the signed-in accounts' repositories, searchable: those that match (at most 200), or
// loading, or none; and what went wrong listing them.
import { ref } from "vue";
import { t } from "@/i18n";
import FilterInput from "@/components/ui/FilterInput.vue";
import { useClone } from "./clone";
import RepoOption from "./RepoOption.vue";
import { shownError } from "@/format";
import Skeleton from "@/components/ui/Skeleton.vue";
import { useFieldShake } from "../shared/formCheck";

const c = useClone();
const list = ref<HTMLElement | null>(null);
useFieldShake(list, () => c.wrong.source);
</script>

<template>
  <FilterInput v-model="c.query" class="mb-5" :placeholder="t('dialogs.clone.search')" :disabled="c.busy" />
  <div ref="list" class="h-[13.75rem] overflow-auto mb-8 border rounded-8" :class="c.wrong.source ? 'border-danger' : 'border-border'" role="listbox">
    <Skeleton v-if="c.loading" class="p-8" :label="t('dialogs.clone.loading', { accounts: c.accounts.join(', ') })" shape="list" :n="7" />
    <template v-else>
      <RepoOption v-for="r in c.filtered" :key="r.fullName" :repo="r" />
      <div v-if="!c.filtered.length" class="p-8 text-muted">{{ c.query ? t("dialogs.clone.noMatch") : t("dialogs.clone.noRepos") }}</div>
    </template>
  </div>
  <p v-if="c.wrong.source" role="alert" class="text-12 text-danger">{{ c.wrong.source }}</p>
  <p v-for="e in c.listErrors" :key="e" class="text-12 text-danger">{{ shownError(e) }}</p>
</template>
