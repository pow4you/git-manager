<script setup lang="ts">
// Box: the kind of layout, and what it means.
import { computed } from "vue";
import type { LayoutKind } from "@/api";
import { t } from "@/i18n";
import Select from "@/components/ui/Select.vue";
import SettingRow from "../fields/SettingRow.vue";
import { useAppVM } from "@/viewmodels/app";

const form = useAppVM().form;

const KINDS = ["", "simple", "environments", "timeboxed", "custom"] as const;
const options = computed(() => KINDS.map((k) => ({ value: k, label: t(`settings.branches.kinds.${k || "none"}`) })));
const kind = computed({
  get: () => form.branching.layout.kind as string,
  set: (k) => form.chooseKind(k as LayoutKind),
});
</script>

<template>
  <SettingRow :label="t('settings.branches.layout')" :hint="t(`settings.branches.hints.${form.branching.layout.kind || 'none'}`)">
    <Select v-model="kind" class="min-w-[13rem] max-w-full px-8" :options="options" :label="t('settings.branches.layout')" />
  </SettingRow>
</template>
