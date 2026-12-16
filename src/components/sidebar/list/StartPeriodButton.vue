<script setup lang="ts">
// Element: in the Work header while this period has no branch yet: creates it and switches to it.
import { computed } from "vue";
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";

const repo = useRepoStore();
const operations = useOperationsStore();

const period = computed(() => {
  const p = repo.roles?.period;
  return t(p === "day" ? "sidebar.period.day" : p === "week" ? "sidebar.period.week" : "sidebar.period.sprint");
});
</script>

<template>
  <button
    v-if="repo.roles && !repo.roles.hasCurrentPeriod"
    class="mini start"
    :title="
      t('sidebar.startPeriodTitle', {
        branch: repo.roles.currentPeriod ?? '',
        from: repo.roles.integration ?? t('sidebar.theDefaultBranch'),
      })
    "
    @click="operations.startPeriod()"
  >
    {{ t("sidebar.startPeriod", { period }) }}
  </button>
</template>

<style scoped>
/* Sits in an uppercase section header; the label keeps its own case. */
.start {
  flex: none;
  padding: 0 var(--s5);
  font-size: var(--fs-xs);
  line-height: 1rem;
  text-transform: none;
  letter-spacing: 0;
  font-weight: 500;
}
</style>
