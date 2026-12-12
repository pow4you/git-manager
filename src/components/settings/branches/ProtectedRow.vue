<script setup lang="ts">
// Box: the branches the layout protects, and what that means.
import { t } from "@/i18n";
import { useSettingsFormStore } from "@/stores/settingsForm";
import SettingHint from "../fields/SettingHint.vue";
import SettingRow from "../fields/SettingRow.vue";

const form = useSettingsFormStore();
</script>

<template>
  <SettingRow :label="t('settings.branches.protected')" div>
    <span class="mono">{{ form.protectedList || t("settings.branches.none") }}</span>
    <SettingHint>{{ t("settings.branches.protectedHint") }}</SettingHint>
  </SettingRow>
</template>
