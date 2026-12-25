<script setup lang="ts">
// Box: Help and logs: the Git log and the log files, how much goes into them, reports of crashes, and
// feedback.
import { FolderOpenIcon, MessageCircleMoreIcon, ScrollTextIcon } from "@lucide/vue";
import type { LogLevel } from "@/gateway/app";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import { useUiStore } from "@/stores/ui";
import { useAppVM } from "@/viewmodels/app";
import SectionTitle from "../fields/SectionTitle.vue";
import SettingRow from "../fields/SettingRow.vue";
import SettingsGroup from "../fields/SettingsGroup.vue";
import SettingSelect from "../fields/SettingSelect.vue";
import SwitchRow from "../fields/SwitchRow.vue";

const app = useAppVM();
const ui = useUiStore();
const LOG_LEVELS: LogLevel[] = ["", "error", "warn", "info", "debug", "trace"];
</script>

<template>
  <section>
    <SectionTitle>{{ t("settings.sections.help") }}</SectionTitle>
    <SettingsGroup :title="t('settings.help.wrong')">
      <SettingRow :label="t('settings.help.gitLog')" :hint="t('settings.help.gitLogHint')" div>
        <Button @click="ui.jump('log')"><ScrollTextIcon :size="14" aria-hidden="true" />{{ t("settings.help.openGitLog") }}</Button>
      </SettingRow>
      <SettingRow :label="t('settings.help.feedback')" :hint="t('settings.help.feedbackHint')" div>
        <Button @click="app.feedback.open()"><MessageCircleMoreIcon :size="14" aria-hidden="true" />{{ t("settings.help.sendFeedback") }}</Button>
      </SettingRow>
      <SwitchRow
        :model-value="app.values.offerReports"
        :label="t('settings.help.offerReports')"
        :hint="t('settings.help.offerReportsHint')"
        @update:model-value="app.form.update({ offerReports: $event })"
      />
    </SettingsGroup>
    <SettingsGroup :title="t('settings.help.logs')">
      <SettingRow :label="t('settings.help.logFiles')" :hint="t('settings.help.logFilesHint')" div>
        <Button @click="app.gitLog.openFolder"><FolderOpenIcon :size="14" aria-hidden="true" />{{ t("settings.help.openLogFolder") }}</Button>
      </SettingRow>
      <SettingRow :label="t('settings.help.logLevel')">
        <SettingSelect :model-value="app.values.logLevel" @update:model-value="app.form.update({ logLevel: $event as LogLevel })">
          <SelectOption v-for="l in LOG_LEVELS" :key="l" :value="l">{{ t(`settings.help.logLevels.${l || "default"}`) }}</SelectOption>
        </SettingSelect>
      </SettingRow>
    </SettingsGroup>
  </section>
</template>
