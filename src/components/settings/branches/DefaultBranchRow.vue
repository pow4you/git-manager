<script setup lang="ts">
// Box: the default branch: detected or chosen, and where the detected one came from.
import { computed } from "vue";
import { t } from "@/i18n";
import { useRepoStore } from "@/stores/repo";
import { useSettingsFormStore } from "@/stores/settingsForm";
import SettingHint from "../fields/SettingHint.vue";
import SettingRow from "../fields/SettingRow.vue";
import SettingSelect from "../fields/SettingSelect.vue";
import SelectOption from "@/components/ui/SelectOption.vue";

const form = useSettingsFormStore();
const repo = useRepoStore();

const SOURCES: Record<string, () => string> = {
  setting: () => t("settings.branches.sources.setting"),
  "origin/HEAD": () => t("settings.branches.sources.originHead"),
  github: () => t("settings.branches.sources.github"),
  "init.defaultBranch": () => t("settings.branches.sources.initDefault"),
  name: () => t("settings.branches.sources.name"),
};

const note = computed(() => {
  const i = repo.branchInfo;
  if (!i) return "";
  if (!i.defaultBranch) return t("settings.branches.noDefault");
  const source = SOURCES[i.defaultSource]?.() ?? i.defaultSource;
  return t("settings.branches.defaultNow", { branch: i.defaultBranch, source });
});
</script>

<template>
  <SettingRow :label="t('settings.branches.defaultBranch')">
    <SettingSelect
      :model-value="form.branching.defaultBranch"
      @update:model-value="form.saveBranching({ defaultBranch: $event })"
    >
      <SelectOption value="">{{ t("settings.branches.detect") }}</SelectOption>
      <SelectOption v-for="b in form.localBranches" :key="b" :value="b">{{ b }}</SelectOption>
    </SettingSelect>
    <SettingHint>{{ note }}</SettingHint>
  </SettingRow>
</template>
