<script setup lang="ts">
// Box: how long a work branch lasts (day, week or sprint, with today's name), and this period's
// branch.
import type { Period } from "@/api";
import { t } from "@/i18n";
import { useSettingsFormStore } from "@/stores/settingsForm";
import SettingHint from "../fields/SettingHint.vue";
import SettingRow from "../fields/SettingRow.vue";
import SettingSelect from "../fields/SettingSelect.vue";
import SelectOption from "@/components/ui/SelectOption.vue";

const form = useSettingsFormStore();
</script>

<template>
  <SettingRow :label="t('settings.branches.period')">
    <SettingSelect
      :model-value="form.branching.layout.period || (form.branching.layout.kind === 'timeboxed' ? 'day' : '')"
      @update:model-value="form.setPeriod($event as Period)"
    >
      <SelectOption v-if="form.branching.layout.kind === 'custom'" value="">{{ t("settings.branches.periodNone") }}</SelectOption>
      <SelectOption value="day">{{ t("settings.branches.day", { name: form.periodExamples.day }) }}</SelectOption>
      <SelectOption value="week">{{ t("settings.branches.week", { name: form.periodExamples.week }) }}</SelectOption>
      <SelectOption value="sprint">{{ t("settings.branches.sprint", { name: form.periodExamples.sprint }) }}</SelectOption>
    </SettingSelect>
    <SettingHint v-if="form.roles?.currentPeriod">{{
      t("settings.branches.thisPeriod", { name: form.roles.currentPeriod })
    }}</SettingHint>
  </SettingRow>
</template>
