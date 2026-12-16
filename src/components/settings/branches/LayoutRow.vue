<script setup lang="ts">
// Box: the kind of layout, and what it means.
import { computed } from "vue";
import type { LayoutKind } from "@/api";
import { t } from "@/i18n";
import { useSettingsFormStore } from "@/stores/settingsForm";
import Select from "@/components/ui/Select.vue";
import SettingHint from "../fields/SettingHint.vue";
import SettingRow from "../fields/SettingRow.vue";

const form = useSettingsFormStore();

const KINDS = ["", "simple", "environments", "timeboxed", "custom"] as const;
const options = computed(() => KINDS.map((k) => ({ value: k, label: t(`settings.branches.kinds.${k || "none"}`) })));
const kind = computed({
  get: () => form.branching.layout.kind as string,
  set: (k) => form.chooseKind(k as LayoutKind),
});
</script>

<template>
  <SettingRow :label="t('settings.branches.layout')">
    <Select v-model="kind" class="justify-self-start min-w-[16.25rem] px-8" :options="options" :label="t('settings.branches.layout')" />
    <SettingHint>{{ t(`settings.branches.hints.${form.branching.layout.kind || "none"}`) }}</SettingHint>
  </SettingRow>
</template>
