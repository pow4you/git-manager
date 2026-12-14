<script setup lang="ts">
// Element: opens or closes Settings; pressed while it is open.
import { SettingsIcon } from "lucide-vue-next";
import { t } from "@/i18n";
import { useUiStore } from "@/stores/ui";

const ui = useUiStore();
</script>

<template>
  <button
    class="icon"
    :class="{ active: ui.view === 'settings' }"
    data-settings-toggle
    :title="t('toolbar.settings')"
    :aria-label="t('toolbar.settings')"
    :aria-pressed="ui.view === 'settings'"
    @click="ui.toggleSettings"
  >
    <SettingsIcon :size="16" :stroke-width="1.75" aria-hidden="true" />
  </button>
</template>

<style scoped>
.icon.active {
  color: var(--accent);
  background: color-mix(in srgb, var(--accent) 12%, transparent);
}
</style>
