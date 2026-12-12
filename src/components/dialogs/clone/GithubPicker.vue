<script setup lang="ts">
// Box: the signed-in accounts' repositories, searchable, and what went wrong listing them.
import { t } from "@/i18n";
import DialogInput from "../shared/DialogInput.vue";
import { useClone } from "./clone";
import RepoList from "./RepoList.vue";

const c = useClone();
</script>

<template>
  <DialogInput v-model="c.query" class="search" :placeholder="t('dialogs.clone.search')" :disabled="c.busy" spellcheck="false" />
  <RepoList />
  <p v-for="e in c.listErrors" :key="e" class="problem">{{ e }}</p>
</template>

<style scoped>
.search {
  width: 100%;
  box-sizing: border-box;
  margin-bottom: 0.375rem;
}

.problem {
  font-size: 0.75rem;
  color: var(--danger);
}
</style>
