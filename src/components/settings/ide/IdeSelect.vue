<script setup lang="ts">
// Box: a choice of IDE: none (the first option, named by `empty`), each IDE found, or a custom
// command.
import { t } from "@/i18n";
import SettingRow from "../fields/SettingRow.vue";
import SettingSelect from "../fields/SettingSelect.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import { useAppVM } from "@/viewmodels/app";

defineProps<{ empty: string; label: string; hint?: string }>();
const form = useAppVM().form;
const value = defineModel<string>({ required: true });
</script>

<template>
  <SettingRow :label="label" :hint="hint">
    <SettingSelect v-model="value">
      <SelectOption value="">{{ empty }}</SelectOption>
      <SelectOption v-for="i in form.ides" :key="i.id" :value="i.id">{{ i.name }}{{ i.version ? ` ${i.version}` : "" }}</SelectOption>
      <SelectOption value="custom">{{ t("settings.ide.custom") }}</SelectOption>
    </SettingSelect>
  </SettingRow>
</template>
