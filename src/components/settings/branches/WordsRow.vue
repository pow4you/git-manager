<script setup lang="ts">
// Box: how many words of the message go into {name}.
import { t } from "@/i18n";
import DraftInput from "../fields/DraftInput.vue";
import SettingRow from "../fields/SettingRow.vue";
</script>

<template>
  <SettingRow :label="t('settings.branches.words')">
    <span>
      {{ t("settings.branches.wordsBefore") }}
      <DraftInput field="words" num min="1" max="8" />
      {{ t("settings.branches.wordsAfter") }}
    </span>
  </SettingRow>
</template>
