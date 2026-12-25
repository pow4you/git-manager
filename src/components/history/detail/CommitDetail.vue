<script setup lang="ts">
// Box: the right-hand pane of History for a commit: its header, how many files it changed (and how
// to preview one), what a partial clone has not downloaded of it, and the files. While no commit is shown, a note.
import { storeToRefs } from "pinia";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import CommitFiles from "./CommitFiles.vue";
import CommitHeader from "./CommitHeader.vue";
import { useHistoryVM } from "@/viewmodels/history";
import Skeleton from "@/components/ui/Skeleton.vue";

const history = useHistoryVM();
const { detail } = storeToRefs(history);
</script>

<template>
  <section class="detail flex flex-col min-w-0 min-h-0 border-l border-border select-text">
    <div v-if="!detail && history.loading" class="flex flex-col gap-21 py-21 px-13">
      <Skeleton :label="t('history.detail.loading')" shape="facts" :n="5" />
      <Skeleton label="" shape="list" :n="3" />
    </div>
    <div v-else-if="!detail" class="py-21 px-13 text-muted">{{ t("history.detail.empty") }}</div>
    <template v-else>
      <CommitHeader :commit="detail" />
      <div class="flex flex-wrap gap-x-5 gap-y-2 pt-8 px-13 pb-5 text-12 text-muted [overflow-wrap:anywhere]">
        <span>{{ t("history.detail.files", detail.files.length) }}</span>
        <span v-if="detail.parents.length > 1">{{ t("history.detail.firstParent") }}</span>
        <span class="ml-auto">{{ t("history.previewHint") }}</span>
      </div>
      <p v-if="detail.missing" class="mt-0 mx-13 mb-5 text-12 text-muted">
        {{ t("history.detail.missing", { n: detail.missing.toLocaleString() }, detail.missing) }}
        <Button variant="link" :disabled="history.loading" :title="t('history.detail.downloadTitle')" @click="history.downloadCommit()">
          {{ t("history.detail.download") }}
        </Button>
      </p>
      <CommitFiles :key="detail.hash" class="flex-1 min-h-0 pb-8 select-none" :commit="detail" />
    </template>
  </section>
</template>
