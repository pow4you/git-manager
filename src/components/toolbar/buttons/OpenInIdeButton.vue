<script setup lang="ts">
// Element: opens the repository in the IDE chosen in Settings.
import { SquareArrowOutUpRightIcon } from "lucide-vue-next";
import ToolbarButton from "../ToolbarButton.vue";
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { useSettingsStore } from "@/stores/settings";

const operations = useOperationsStore();
const settings = useSettingsStore();
</script>

<template>
  <ToolbarButton
    :icon="SquareArrowOutUpRightIcon"
    :label="t('toolbar.openInIde', { ide: settings.ideName })"
    collapse
    :title="t('toolbar.openInIdeTitle', { ide: settings.ideName })"
    @click="operations.openInIde()"
  />
</template>
