<script setup lang="ts">
// Box: above the file list: stage or unstage all, how many files changed, and Suggest stage.
import { t } from "@/i18n";
import { useRepoStore } from "@/stores/repo";
import StageAllCheckbox from "./StageAllCheckbox.vue";
import SuggestStageButton from "./SuggestStageButton.vue";

const repo = useRepoStore();
</script>

<template>
  <header class="list-head">
    <StageAllCheckbox />
    <span>{{ t("changes.changedFiles", repo.files.length) }}</span>
    <SuggestStageButton class="end" />
  </header>
</template>

<style scoped>
.list-head {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.5rem 0.75rem;
  border-bottom: 0.0625rem solid var(--border);
  font-weight: 600;
}

.end {
  margin-left: auto;
}
</style>
