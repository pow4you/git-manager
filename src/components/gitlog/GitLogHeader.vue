<script setup lang="ts">
// Box: the Git log's title and count, its filters, and the log folder.
import { api } from "@/api";
import { t } from "@/i18n";
import { useGitLogStore } from "@/stores/gitLog";
import { useNoticesStore } from "@/stores/notices";
import DialogCheck from "@/components/dialogs/shared/DialogCheck.vue";
import FilterInput from "@/components/ui/FilterInput.vue";

const log = useGitLogStore();
const openFolder = () => api.openLogFolder().catch((e) => useNoticesStore().fail(e));
</script>

<template>
  <header>
    <div class="title">
      <h2>{{ t("gitLog.title") }}</h2>
      <span class="muted">{{ t("gitLog.count", { shown: log.shown.length, n: log.calls.length }, log.calls.length) }}</span>
      <button class="open" :title="t('gitLog.openFolderHint')" @click="openFolder">{{ t("gitLog.openFolder") }}</button>
    </div>
    <p class="muted">{{ t("gitLog.intro") }}</p>
    <div class="filters">
      <FilterInput v-model="log.query" class="filter" :placeholder="t('gitLog.filter')" />
      <DialogCheck v-model="log.thisRepo">{{ t("gitLog.thisRepo") }}</DialogCheck>
      <DialogCheck v-model="log.changesOnly">{{ t("gitLog.changesOnly") }}</DialogCheck>
    </div>
  </header>
</template>

<style scoped>
header {
  padding: var(--s13) var(--s21) var(--s8);
  border-bottom: 0.0625rem solid var(--border);
}

.title {
  display: flex;
  align-items: baseline;
  gap: var(--s8);
}

h2 {
  margin: 0;
  font-size: var(--fs-md);
}

.open {
  margin-left: auto;
}

p {
  margin: var(--s5) 0 var(--s8);
}

.filters {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--s8) var(--s21);
}

.filter {
  flex: 0 1 21rem;
}
</style>
