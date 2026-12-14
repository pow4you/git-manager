<script setup lang="ts">
// Element: opens or closes Settings; pressed while it is open.
import { SettingsIcon } from "lucide-vue-next";
import ToolbarButton from "../ToolbarButton.vue";
import { t } from "@/i18n";
import { useUiStore } from "@/stores/ui";

const ui = useUiStore();
</script>

<template>
  <ToolbarButton
    :icon="SettingsIcon"
    :label="t('toolbar.settings')"
    icon-only
    :pressed="ui.view === 'settings'"
    data-settings-toggle
    :title="t('toolbar.settings')"
    @click="ui.toggleSettings"
  />
</template>
