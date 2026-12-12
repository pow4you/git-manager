<script setup lang="ts">
// Box: the name and command of a custom IDE, for all repositories or for this one.
import { t } from "@/i18n";
import DraftInput from "../fields/DraftInput.vue";
import SettingRow from "../fields/SettingRow.vue";

defineProps<{ scope: "global" | "repo" }>();
const EXAMPLE = '"C:\\Tools\\editor.exe" {repo} --goto {file}:{line}';
</script>

<template>
  <SettingRow :label="t('settings.ide.name')">
    <DraftInput :field="scope === 'global' ? 'globalName' : 'repoName'" />
  </SettingRow>
  <SettingRow :label="t('settings.ide.command')">
    <DraftInput
      :field="scope === 'global' ? 'globalCommand' : 'repoCommand'"
      mono
      :placeholder="scope === 'global' ? EXAMPLE : undefined"
    />
  </SettingRow>
</template>
