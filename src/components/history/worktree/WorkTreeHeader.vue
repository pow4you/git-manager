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
  padding: var(--s13) var(--s13) var(--s8);
  border-bottom: 0.0625rem solid var(--border);
}

h2 {
  margin: 0 0 var(--s5);
  font-size: var(--fs-md);
  font-weight: 600;
}

.line {
  margin: 0 0 var(--s8);
}
</style>
