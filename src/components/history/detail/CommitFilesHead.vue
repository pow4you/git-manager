<script setup lang="ts">
// Box of text: how many files the commit changed, and how to preview one.
import type { CommitDetail } from "@/api";
import { t } from "@/i18n";

defineProps<{ commit: CommitDetail }>();
</script>

<template>
  <div class="files-head muted">
    <span>{{ t("history.detail.files", commit.files.length) }}</span>
    <span v-if="commit.parents.length > 1">{{ t("history.detail.firstParent") }}</span>
    <span class="hint">{{ t("history.previewHint") }}</span>
  </div>
</template>

<style scoped>
.files-head {
  display: flex;
  flex-wrap: wrap;
  gap: var(--s2) var(--s5);
  padding: var(--s8) var(--s13) var(--s5);
  font-size: var(--fs-sm);
}

.files-head > * {
  white-space: nowrap;
}

.files-head .hint {
  margin-left: auto;
}
</style>
