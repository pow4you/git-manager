<script setup lang="ts">
// Box: a sprint's length and when sprint 1 started.
import { t } from "@/i18n";
import DraftInput from "../fields/DraftInput.vue";
import SettingRow from "../fields/SettingRow.vue";
</script>

<template>
  <SettingRow :label="t('settings.branches.sprintLength')">
    <span>
      <DraftInput field="sprintDays" num min="1" max="90" placeholder="14" />
      {{ t("settings.branches.sprintDays") }}
    </span>
  </SettingRow>
  <SettingRow :label="t('settings.branches.sprintStart')">
    <DraftInput field="sprintStart" type="date" />
  </SettingRow>
</template>
