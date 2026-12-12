<script setup lang="ts">
// Box: the right-hand pane when the graph's "Uncommitted changes" row is selected: a header, and
// the work tree's files (click one to preview it below the graph).
import { t } from "@/i18n";
import WorkTreeFiles from "./WorkTreeFiles.vue";
import WorkTreeHeader from "./WorkTreeHeader.vue";
</script>

<template>
  <aside class="detail">
    <WorkTreeHeader />
    <div class="files-head muted">{{ t("history.previewHint") }}</div>
    <WorkTreeFiles class="files" />
  </aside>
</template>

<style scoped>
.detail {
  display: flex;
  flex-direction: column;
  min-height: 0;
  min-width: 0;
  border-left: 0.0625rem solid var(--border);
}

.files-head {
  padding: 0.5rem 1rem 0.25rem;
  font-size: 0.75rem;
}

.files {
  flex: 1;
  min-height: 0;
  padding-bottom: 0.5rem;
}
</style>
