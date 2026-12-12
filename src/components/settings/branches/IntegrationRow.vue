<script setup lang="ts">
// Box: the integration branch: the default branch, or one chosen.
import { t } from "@/i18n";
import { useRepoStore } from "@/stores/repo";
import { useSettingsFormStore } from "@/stores/settingsForm";
import SettingRow from "../fields/SettingRow.vue";
import SettingSelect from "../fields/SettingSelect.vue";

const form = useSettingsFormStore();
const repo = useRepoStore();
</script>

<template>
  <SettingRow :label="t('settings.branches.integration')">
    <SettingSelect
      :value="form.branching.layout.integration"
      @change="form.saveLayout({ integration: ($event.target as HTMLSelectElement).value })"
    >
      <option value="">
        {{
          repo.branchInfo?.defaultBranch
            ? t("settings.branches.theDefaultNamed", { branch: repo.branchInfo.defaultBranch })
            : t("settings.branches.theDefault")
        }}
      </option>
      <option v-for="b in form.localBranches" :key="b" :value="b">{{ b }}</option>
    </SettingSelect>
  </SettingRow>
</template>
