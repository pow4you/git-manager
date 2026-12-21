<script setup lang="ts">
// Element: a choice of IDE: none (the first option, named by `empty`), each IDE found, or a custom
// command.
import { t } from "@/i18n";
import SettingSelect from "../fields/SettingSelect.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import { useAppVM } from "@/viewmodels/app";

defineProps<{ empty: string }>();
const form = useAppVM().form;
const value = defineModel<string>({ required: true });
</script>

<template>
  <SettingSelect v-model="value">
    <SelectOption value="">{{ empty }}</SelectOption>
    <SelectOption v-for="i in form.ides" :key="i.id" :value="i.id">{{ i.name }}{{ i.version ? ` ${i.version}` : "" }}</SelectOption>
    <SelectOption value="custom">{{ t("settings.ide.custom") }}</SelectOption>
  </SettingSelect>
</template>
