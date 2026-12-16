<script setup lang="ts">
// Box: the integration branch: the default branch, or one chosen.
import { t } from "@/i18n";
import { useRepoStore } from "@/stores/repo";
import { useSettingsFormStore } from "@/stores/settingsForm";
import SettingRow from "../fields/SettingRow.vue";
import SettingSelect from "../fields/SettingSelect.vue";
import SelectOption from "@/components/ui/SelectOption.vue";

const form = useSettingsFormStore();
const repo = useRepoStore();
</script>

<template>
  <SettingRow :label="t('settings.branches.integration')">
    <SettingSelect
      :model-value="form.branching.layout.integration"
      @update:model-value="form.saveLayout({ integration: $event })"
    >
      <SelectOption value="">
        {{
          repo.branchInfo?.defaultBranch
            ? t("settings.branches.theDefaultNamed", { branch: repo.branchInfo.defaultBranch })
            : t("settings.branches.theDefault")
        }}
      </SelectOption>
      <SelectOption v-for="b in form.localBranches" :key="b" :value="b">{{ b }}</SelectOption>
    </SettingSelect>
  </SettingRow>
</template>
