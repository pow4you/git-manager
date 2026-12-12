<script setup lang="ts">
// Box: the pattern new branch names follow, and what its placeholders mean (or why it is not
// valid).
import { t } from "@/i18n";
import { useSettingsFormStore, validPattern } from "@/stores/settingsForm";
import DraftInput from "../fields/DraftInput.vue";
import SettingHint from "../fields/SettingHint.vue";
import SettingRow from "../fields/SettingRow.vue";

const form = useSettingsFormStore();
const PLACEHOLDER = "{type}/{name}";
</script>

<template>
  <SettingRow :label="t('settings.branches.pattern')">
    <DraftInput field="pattern" mono :placeholder="PLACEHOLDER" />
    <SettingHint v-if="!validPattern(form.drafts.pattern)" error>{{ t("settings.branches.patternInvalid") }}</SettingHint>
    <SettingHint v-else>{{ t("settings.branches.patternHint") }}</SettingHint>
  </SettingRow>
</template>
