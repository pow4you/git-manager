<script setup lang="ts">
// Box: the branches of the chosen layout: integration, testing and production for environments,
// the period for time-boxed (both for custom), and which branches that protects.
import { computed } from "vue";
import { useSettingsFormStore } from "@/stores/settingsForm";
import IntegrationRow from "./IntegrationRow.vue";
import PeriodRow from "./PeriodRow.vue";
import ProtectedRow from "./ProtectedRow.vue";
import SprintRows from "./SprintRows.vue";
import StageBranchRows from "./StageBranchRows.vue";

const form = useSettingsFormStore();
const kind = computed(() => form.branching.layout.kind);
</script>

<template>
  <IntegrationRow />
  <StageBranchRows v-if="kind === 'environments' || kind === 'custom'" />
  <template v-if="kind === 'timeboxed' || kind === 'custom'">
    <PeriodRow />
    <SprintRows v-if="form.branching.layout.period === 'sprint'" />
  </template>
  <ProtectedRow />
</template>
