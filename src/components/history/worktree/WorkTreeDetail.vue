<script setup lang="ts">
// Box: the right-hand pane when the graph's "Uncommitted changes" row is selected: a header, and
// the work tree's files (click one to preview it below the graph).
import { t } from "@/i18n";
import WorkTreeFiles from "./WorkTreeFiles.vue";
import WorkTreeHeader from "./WorkTreeHeader.vue";
</script>

<template>
  <aside class="detail flex flex-col min-h-0 min-w-0 border-l border-border">
    <WorkTreeHeader />
    <div class="pt-8 px-13 pb-5 text-12 text-muted">{{ t("history.previewHint") }}</div>
    <WorkTreeFiles class="flex-1 min-h-0 pb-8" />
  </aside>
</template>
