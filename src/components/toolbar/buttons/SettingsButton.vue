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
.icon {
  display: inline-flex;
  align-items: center;
  padding: var(--s5) var(--s5);
}

.icon.active {
  background: var(--bg);
  border-color: var(--accent, var(--border));
  box-shadow: inset 0 0.0625rem 0.125rem rgb(0 0 0 / 0.12);
}
</style>
