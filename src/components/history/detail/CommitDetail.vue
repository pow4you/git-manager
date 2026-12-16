<script setup lang="ts">
// Box: the right-hand pane of History for a commit: its header, how many files it changed (and how
// to preview one), and the files. While no commit is shown, a note.
import { storeToRefs } from "pinia";
import { t } from "@/i18n";
import { useHistoryStore } from "@/stores/history";
import CommitFiles from "./CommitFiles.vue";
import CommitHeader from "./CommitHeader.vue";

const history = useHistoryStore();
const { detail } = storeToRefs(history);
</script>

<template>
  <section class="detail flex flex-col min-h-0 border-l border-border select-text">
    <div v-if="!detail" class="py-21 px-13 text-muted">
      {{ history.loading ? t("history.detail.loading") : t("history.detail.empty") }}
    </div>
    <template v-else>
      <CommitHeader :commit="detail" />
      <div class="flex flex-wrap gap-x-5 gap-y-2 pt-8 px-13 pb-5 text-12 text-muted *:whitespace-nowrap">
        <span>{{ t("history.detail.files", detail.files.length) }}</span>
        <span v-if="detail.parents.length > 1">{{ t("history.detail.firstParent") }}</span>
        <span class="ml-auto">{{ t("history.previewHint") }}</span>
      </div>
      <CommitFiles class="flex-1 min-h-0 pb-8 select-none" :commit="detail" />
    </template>
  </section>
</template>
