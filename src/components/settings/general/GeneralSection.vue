<script setup lang="ts">
// Box: General: theme, when remote branches count as stale, staying in sync (background fetch,
// reloading on focus), which hosts run GitHub or GitLab, what the history graph shows, and how
// much goes into the log files.
import { t } from "@/i18n";
import CheckRow from "../fields/CheckRow.vue";
import DraftInput from "../fields/DraftInput.vue";
import SectionTitle from "../fields/SectionTitle.vue";
import SettingHint from "../fields/SettingHint.vue";
import SettingRow from "../fields/SettingRow.vue";
import SettingSelect from "../fields/SettingSelect.vue";
import type { LogLevel } from "@/api";
import { useSettingsStore } from "@/stores/settings";
import { useSettingsFormStore } from "@/stores/settingsForm";
import ForgeHostsRow from "./ForgeHostsRow.vue";
import ThemeSwitch from "./ThemeSwitch.vue";
import SelectOption from "@/components/ui/SelectOption.vue";

const form = useSettingsFormStore();
const settings = useSettingsStore();
const LOG_LEVELS: LogLevel[] = ["", "error", "warn", "info", "debug", "trace"];
</script>

<template>
  <section>
    <SectionTitle>{{ t("settings.sections.general") }}</SectionTitle>
    <SettingRow :label="t('settings.general.theme')" div>
      <ThemeSwitch />
    </SettingRow>
    <SettingRow :label="t('settings.general.stale')">
      <span>
        {{ t("settings.general.staleBefore") }}
        <DraftInput field="staleDays" num min="1" max="3650" />
        {{ t("settings.general.staleAfter") }}
      </span>
      <SettingHint>{{ t("settings.general.staleHint") }}</SettingHint>
    </SettingRow>
    <SettingRow :label="t('settings.general.fetch')">
      <span>
        {{ t("settings.general.fetchBefore") }}
        <DraftInput field="fetchMinutes" num min="0" max="1440" />
        {{ t("settings.general.fetchAfter") }}
      </span>
      <SettingHint>{{ t("settings.general.fetchHint") }}</SettingHint>
    </SettingRow>
    <CheckRow
      :model-value="settings.values.refreshOnFocus"
      @update:model-value="form.update({ refreshOnFocus: $event })"
      >{{ t("settings.general.refreshOnFocus") }}</CheckRow
    >
    <CheckRow
      :model-value="settings.values.githubOnFocus"
      :disabled="!settings.values.refreshOnFocus"
      @update:model-value="form.update({ githubOnFocus: $event })"
      >{{ t("settings.general.githubOnFocus") }}</CheckRow
    >
    <ForgeHostsRow />
    <CheckRow
      :model-value="settings.values.authorPictures"
      @update:model-value="form.update({ authorPictures: $event })"
      >{{ t("settings.general.authorPictures") }}</CheckRow
    >
    <CheckRow
      :model-value="settings.values.graphStashes"
      @update:model-value="form.update({ graphStashes: $event })"
      >{{ t("settings.general.graphStashes") }}</CheckRow
    >
    <SettingRow :label="t('settings.general.logLevel')">
      <SettingSelect
        :model-value="settings.values.logLevel"
        @update:model-value="form.update({ logLevel: $event as LogLevel })"
      >
        <SelectOption v-for="l in LOG_LEVELS" :key="l" :value="l">{{ t(`settings.general.logLevels.${l || "default"}`) }}</SelectOption>
      </SettingSelect>
      <SettingHint>{{ t("settings.general.logLevelHint") }}</SettingHint>
    </SettingRow>
  </section>
</template>
