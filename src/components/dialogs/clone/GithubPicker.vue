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
  margin-bottom: var(--s5);
}

.problem {
  font-size: var(--fs-sm);
  color: var(--danger);
}
</style>
