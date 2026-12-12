<script setup lang="ts">
// Element: a choice of IDE: none (the first option, named by `empty`), each IDE found, or a custom
// command.
import { t } from "@/i18n";
import { useSettingsFormStore } from "@/stores/settingsForm";
import SettingSelect from "../fields/SettingSelect.vue";

defineProps<{ empty: string }>();
const form = useSettingsFormStore();
</script>

<template>
  <SettingSelect>
    <option value="">{{ empty }}</option>
    <option v-for="i in form.ides" :key="i.id" :value="i.id">{{ i.name }}{{ i.version ? ` ${i.version}` : "" }}</option>
    <option value="custom">{{ t("settings.ide.custom") }}</option>
  </SettingSelect>
</template>
