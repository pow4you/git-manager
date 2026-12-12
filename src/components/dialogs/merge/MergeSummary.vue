<script setup lang="ts">
// Element: checking, already merged, or how many commits the merge brings (and that the target is
// not checked out).
import { t } from "@/i18n";
import { useMerge } from "./merge";

const m = useMerge();
</script>

<template>
  <p v-if="m.loading" class="summary muted">{{ t("dialogs.merge.checking") }}</p>
  <template v-else-if="m.preview">
    <p v-if="m.preview.alreadyMerged" class="summary">{{ t("dialogs.merge.alreadyMerged", { target: m.target, source: m.source }) }}</p>
    <p v-else class="summary">
      {{ t("dialogs.merge.brings", { source: m.source, target: m.target }, m.preview.commits) }}
      <span v-if="!m.preview.targetCheckedOut" class="muted">{{ t("dialogs.merge.notCheckedOut", { target: m.target }) }}</span>
    </p>
  </template>
</template>

<style scoped>
.summary {
  margin: 1em 0;
}
</style>
