<script setup lang="ts">
// Element: opens the repository in the IDE chosen in Settings.
import { SquareArrowOutUpRightIcon } from "lucide-vue-next";
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { useSettingsStore } from "@/stores/settings";

const operations = useOperationsStore();
const settings = useSettingsStore();
</script>

<template>
  <button :title="t('toolbar.openInIdeTitle', { ide: settings.ideName })" @click="operations.openInIde()">
    <SquareArrowOutUpRightIcon class="ico" :size="15" :stroke-width="1.75" aria-hidden="true" />
    {{ t("toolbar.openInIde", { ide: settings.ideName }) }}
  </button>
</template>
