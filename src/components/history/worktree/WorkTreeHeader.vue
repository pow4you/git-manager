<script setup lang="ts">
// Box: title, the operation in progress if any, the size of the changes, and Open Changes.
import { t } from "@/i18n";
import OpenChangesButton from "./OpenChangesButton.vue";
import OperationNote from "./OperationNote.vue";
import WorkTreeSummary from "./WorkTreeSummary.vue";
</script>

<template>
  <header>
    <h2>{{ t("history.workTreeDetail.title") }}</h2>
    <OperationNote class="line" />
    <WorkTreeSummary class="line" />
    <OpenChangesButton />
  </header>
</template>

<style scoped>
header {
  padding: 0.875rem 1rem 0.625rem;
  border-bottom: 0.0625rem solid var(--border);
}

h2 {
  margin: 0 0 0.375rem;
  font-size: 0.875rem;
  font-weight: 600;
}

.line {
  margin: 0 0 0.625rem;
}
</style>
