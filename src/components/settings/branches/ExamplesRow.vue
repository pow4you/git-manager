<script setup lang="ts">
// Box: example messages and the branch names the pattern makes from them.
import { t } from "@/i18n";
import SettingRow from "../fields/SettingRow.vue";
import NameExamples from "./NameExamples.vue";
</script>

<template>
  <SettingRow :label="t('settings.branches.examples')" div>
    <NameExamples />
  </SettingRow>
</template>
