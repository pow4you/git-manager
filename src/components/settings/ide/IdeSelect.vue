<script setup lang="ts">
// Element: a choice of IDE: none (the first option, named by `empty`), each IDE found, or a custom
// command.
import { t } from "@/i18n";
import { useSettingsFormStore } from "@/stores/settingsForm";
import SettingSelect from "../fields/SettingSelect.vue";
import SelectOption from "@/components/ui/SelectOption.vue";

defineProps<{ empty: string }>();
const form = useSettingsFormStore();
const value = defineModel<string>({ required: true });
</script>

<template>
  <SettingSelect v-model="value">
    <SelectOption value="">{{ empty }}</SelectOption>
    <SelectOption v-for="i in form.ides" :key="i.id" :value="i.id">{{ i.name }}{{ i.version ? ` ${i.version}` : "" }}</SelectOption>
    <SelectOption value="custom">{{ t("settings.ide.custom") }}</SelectOption>
  </SettingSelect>
</template>
