<script setup lang="ts">
// Box: the testing and production branches, typed in.
import { computed } from "vue";
import { t } from "@/i18n";
import { useSettingsFormStore } from "@/stores/settingsForm";
import DraftInput from "../fields/DraftInput.vue";
import SettingHint from "../fields/SettingHint.vue";
import SettingRow from "../fields/SettingRow.vue";

const form = useSettingsFormStore();
const env = computed(() => form.branching.layout.kind === "environments");
</script>

<template>
  <SettingRow :label="t('settings.branches.testing')">
    <DraftInput field="testing" mono :placeholder="env ? 'testing' : t('settings.branches.none')" />
  </SettingRow>
  <SettingRow :label="t('settings.branches.production')">
    <DraftInput field="production" mono :placeholder="env ? 'deploy/prod' : t('settings.branches.none')" />
    <SettingHint>{{ t("settings.branches.promoteHint") }}</SettingHint>
  </SettingRow>
</template>
