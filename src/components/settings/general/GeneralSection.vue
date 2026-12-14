<script setup lang="ts">
// Box: General: theme, when remote branches count as stale, staying in sync (background fetch,
// reloading on focus), and what the history graph shows.
import { t } from "@/i18n";
import CheckRow from "../fields/CheckRow.vue";
import DraftInput from "../fields/DraftInput.vue";
import SectionTitle from "../fields/SectionTitle.vue";
import SettingHint from "../fields/SettingHint.vue";
import SettingRow from "../fields/SettingRow.vue";
import { useSettingsStore } from "@/stores/settings";
import { useSettingsFormStore } from "@/stores/settingsForm";
import ThemeSwitch from "./ThemeSwitch.vue";

const form = useSettingsFormStore();
const settings = useSettingsStore();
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
  </section>
</template>
