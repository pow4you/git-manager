<script setup lang="ts">
// Box: what happened to each branch, with Restore, and how restoring works.
import { t } from "@/i18n";
import BranchList from "./BranchList.vue";
import { targetKey, useCleanup } from "./cleanup";
import ListHead from "./ListHead.vue";
import OutcomeRow from "./OutcomeRow.vue";

const c = useCleanup();
</script>

<template>
  <ListHead :title="t('dialogs.cleanup.result')" />
  <BranchList>
    <OutcomeRow v-for="o in c.outcomes ?? []" :key="targetKey(o.target)" :outcome="o" />
  </BranchList>
  <p class="muted small">{{ t("dialogs.cleanup.restoreExplained") }}</p>
</template>

<style scoped>
.small {
  font-size: var(--fs-sm);
}
</style>
