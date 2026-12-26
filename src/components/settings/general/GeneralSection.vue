<script setup lang="ts">
// Box: General: staying in sync (background fetch, reloading on focus), what the history shows, when
// branches count as old and how long deleted ones are kept, which servers run what,
// and mentioning Git Manager in what people send.
import { t } from "@/i18n";
import { useAppVM } from "@/viewmodels/app";
import DraftInput from "../fields/DraftInput.vue";
import SectionTitle from "../fields/SectionTitle.vue";
import SettingRow from "../fields/SettingRow.vue";
import SettingsGroup from "../fields/SettingsGroup.vue";
import SwitchRow from "../fields/SwitchRow.vue";
import ForgeHosts from "./ForgeHosts.vue";

const settings = useAppVM();
const form = settings.form;
</script>

<template>
  <section>
    <SectionTitle>{{ t("settings.sections.general") }}</SectionTitle>
    <SettingsGroup :title="t('settings.general.sync')">
      <SettingRow :label="t('settings.general.fetch')" :hint="t('settings.general.fetchHint')">
        <DraftInput field="fetchMinutes" num min="0" max="1440" />{{ t("settings.general.minutes") }}
      </SettingRow>
      <SwitchRow
        :model-value="settings.values.refreshOnFocus"
        :label="t('settings.general.refreshOnFocus')"
        :hint="t('settings.general.refreshOnFocusHint')"
        @update:model-value="form.update({ refreshOnFocus: $event })"
      />
      <SwitchRow
        :model-value="settings.values.githubOnFocus"
        :disabled="!settings.values.refreshOnFocus"
        :label="t('settings.general.githubOnFocus')"
        :hint="t('settings.general.githubOnFocusHint')"
        @update:model-value="form.update({ githubOnFocus: $event })"
      />
    </SettingsGroup>
    <SettingsGroup :title="t('settings.general.history')">
      <SwitchRow
        :model-value="settings.values.authorPictures"
        :label="t('settings.general.authorPictures')"
        :hint="t('settings.general.authorPicturesHint')"
        @update:model-value="form.update({ authorPictures: $event })"
      />
      <SwitchRow :model-value="settings.values.graphStashes" :label="t('settings.general.graphStashes')" @update:model-value="form.update({ graphStashes: $event })" />
    </SettingsGroup>
    <SettingsGroup :title="t('settings.general.cleanup')">
      <SettingRow :label="t('settings.general.stale')" :hint="t('settings.general.staleHint')">
        <DraftInput field="staleDays" num min="1" max="3650" />{{ t("settings.general.days") }}
      </SettingRow>
      <SettingRow :label="t('settings.general.archive')" :hint="t('settings.general.archiveHint')">
        <DraftInput field="archiveDays" num min="0" max="3650" />{{ t("settings.general.days") }}
      </SettingRow>
    </SettingsGroup>
    <ForgeHosts />
    <SettingsGroup :title="t('settings.general.support')" :hint="t('settings.general.supportHint')">
      <SwitchRow
        :model-value="settings.values.supportRequests"
        :label="t('settings.general.supportRequests')"
        :hint="t('settings.general.supportRequestsHint')"
        @update:model-value="form.update({ supportRequests: $event })"
      />
      <SwitchRow
        :model-value="settings.values.supportCommits"
        :label="t('settings.general.supportCommits')"
        :hint="t('settings.general.supportCommitsHint')"
        @update:model-value="form.update({ supportCommits: $event })"
      />
    </SettingsGroup>
  </section>
</template>
