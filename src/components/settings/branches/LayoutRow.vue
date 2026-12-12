<script setup lang="ts">
// Box: the kind of layout, and what it means.
import type { LayoutKind } from "@/api";
import { t } from "@/i18n";
import { useSettingsFormStore } from "@/stores/settingsForm";
import SettingHint from "../fields/SettingHint.vue";
import SettingRow from "../fields/SettingRow.vue";
import SettingSelect from "../fields/SettingSelect.vue";

const form = useSettingsFormStore();
</script>

<template>
  <SettingRow :label="t('settings.branches.layout')">
    <SettingSelect
      :value="form.branching.layout.kind"
      @change="form.chooseKind(($event.target as HTMLSelectElement).value as LayoutKind)"
    >
      <option value="">{{ t("settings.branches.kinds.none") }}</option>
      <option value="simple">{{ t("settings.branches.kinds.simple") }}</option>
      <option value="environments">{{ t("settings.branches.kinds.environments") }}</option>
      <option value="timeboxed">{{ t("settings.branches.kinds.timeboxed") }}</option>
      <option value="custom">{{ t("settings.branches.kinds.custom") }}</option>
    </SettingSelect>
    <SettingHint>{{ t(`settings.branches.hints.${form.branching.layout.kind || "none"}`) }}</SettingHint>
  </SettingRow>
</template>
