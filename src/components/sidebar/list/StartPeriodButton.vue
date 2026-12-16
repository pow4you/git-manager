<script setup lang="ts">
// Element: in the Work header while this period has no branch yet: creates it and switches to it.
import { computed } from "vue";
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import Button from "@/components/ui/Button.vue";

const repo = useRepoStore();
const operations = useOperationsStore();

const period = computed(() => {
  const p = repo.roles?.period;
  return t(p === "day" ? "sidebar.period.day" : p === "week" ? "sidebar.period.week" : "sidebar.period.sprint");
});
</script>

<template>
  <!-- Sits in an uppercase section header; the label keeps its own case. -->
  <Button
    v-if="repo.roles && !repo.roles.hasCurrentPeriod"
    class="shrink-0 py-0 px-5 text-10 leading-[1rem] normal-case tracking-normal"
    :title="
      t('sidebar.startPeriodTitle', {
        branch: repo.roles.currentPeriod ?? '',
        from: repo.roles.integration ?? t('sidebar.theDefaultBranch'),
      })
    "
    @click="operations.startPeriod()"
  >
    {{ t("sidebar.startPeriod", { period }) }}
  </Button>
</template>
