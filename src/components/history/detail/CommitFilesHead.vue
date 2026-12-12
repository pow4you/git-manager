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
  gap: 0.125rem 0.375rem;
  padding: 0.5rem 1rem 0.25rem;
  font-size: 0.75rem;
}

.files-head > * {
  white-space: nowrap;
}

.files-head .hint {
  margin-left: auto;
}
</style>
