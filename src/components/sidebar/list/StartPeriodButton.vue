<script setup lang="ts">
// Element: in the Work header while this period has no branch yet: creates it and switches to it.
import { computed } from "vue";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import { useBranchesVM } from "@/viewmodels/branches";


const branches = useBranchesVM();

const period = computed(() => {
  const p = branches.roles?.period;
  return t(p === "day" ? "sidebar.period.day" : p === "week" ? "sidebar.period.week" : "sidebar.period.sprint");
});
</script>

<template>
  <!-- Sits in an uppercase section header; the label keeps its own case. -->
  <Button
    v-if="branches.roles && !branches.roles.hasCurrentPeriod"
    class="shrink-0 py-0 px-5 text-10 leading-pill normal-case tracking-normal"
    :title="
      t('sidebar.startPeriodTitle', {
        branch: branches.roles.currentPeriod ?? '',
        from: branches.roles.integration ?? t('sidebar.theDefaultBranch'),
      })
    "
    @click="branches.startPeriod()"
  >
    {{ t("sidebar.startPeriod", { period }) }}
  </Button>
</template>
