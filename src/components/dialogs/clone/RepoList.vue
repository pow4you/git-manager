<script setup lang="ts">
// Box: the repositories that match (at most 200), or loading, or none.
import { t } from "@/i18n";
import { useClone } from "./clone";
import RepoOption from "./RepoOption.vue";

const c = useClone();
</script>

<template>
  <div class="list" role="listbox">
    <div v-if="c.loading" class="none muted">{{ t("dialogs.clone.loading", { accounts: c.accounts.join(", ") }) }}</div>
    <template v-else>
      <RepoOption v-for="r in c.filtered" :key="r.fullName" :repo="r" />
      <div v-if="!c.filtered.length" class="none muted">{{ c.query ? t("dialogs.clone.noMatch") : t("dialogs.clone.noRepos") }}</div>
    </template>
  </div>
</template>

<style scoped>
.list {
  height: 13.75rem;
  overflow: auto;
  margin-bottom: var(--s8);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
}

.none {
  padding: var(--s8);
}
</style>
