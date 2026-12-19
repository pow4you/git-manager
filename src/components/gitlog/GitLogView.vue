<script setup lang="ts">
// Box: the Git log view: its title and count, the log folder, its filters, then the commands,
// newest first. Read again every few seconds while it is open.
import { FolderOpenIcon } from "@lucide/vue";
import { onBeforeUnmount, onMounted } from "vue";
import { api } from "@/api";
import { t } from "@/i18n";
import { callKey, useGitLogStore } from "@/stores/gitLog";
import { useNoticesStore } from "@/stores/notices";
import DialogCheck from "@/components/dialogs/shared/DialogCheck.vue";
import Button from "@/components/ui/Button.vue";
import FilterInput from "@/components/ui/FilterInput.vue";
import GitLogRow from "./GitLogRow.vue";

const log = useGitLogStore();
const openFolder = () => api.openLogFolder().catch((e) => useNoticesStore().fail(e));
let timer: ReturnType<typeof setInterval> | undefined;
onMounted(() => {
  void log.load();
  timer = setInterval(() => void log.load(), 3_000);
});
onBeforeUnmount(() => clearInterval(timer));
</script>

<template>
  <div class="flex flex-col min-h-0 min-w-0">
    <header class="pt-13 px-21 pb-8 border-b border-border">
      <div class="flex items-baseline gap-8">
        <h2 class="m-0 text-16">{{ t("gitLog.title") }}</h2>
        <span class="text-muted">{{ t("gitLog.count", { shown: log.shown.length, n: log.calls.length }, log.calls.length) }}</span>
        <Button class="ml-auto" :title="t('gitLog.openFolderHint')" @click="openFolder"><FolderOpenIcon :size="14" aria-hidden="true" />{{ t("gitLog.openFolder") }}</Button>
      </div>
      <p class="mt-5 mx-0 mb-8 text-muted">{{ t("gitLog.intro") }}</p>
      <div class="flex flex-wrap items-center gap-y-8 gap-x-21">
        <FilterInput autofocus v-model="log.query" class="flex-[0_1_21rem]" :placeholder="t('gitLog.filter')" />
        <DialogCheck v-model="log.thisRepo">{{ t("gitLog.thisRepo") }}</DialogCheck>
        <DialogCheck v-model="log.changesOnly">{{ t("gitLog.changesOnly") }}</DialogCheck>
      </div>
    </header>
    <ol class="flex-1 min-h-0 overflow-y-auto m-0 pt-5 px-0 pb-21 list-none">
      <GitLogRow v-for="c in log.shown" :key="callKey(c)" :call="c" />
      <li v-if="!log.shown.length" class="p-21 text-muted">{{ t("gitLog.empty") }}</li>
    </ol>
  </div>
</template>
