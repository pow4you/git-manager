<script setup lang="ts">
// Element: shows one Settings section.
import { t } from "@/i18n";
import type { SettingsSection } from "@/stores/ui";
import { useUiStore } from "@/stores/ui";

const props = defineProps<{ section: SettingsSection }>();
const ui = useUiStore();
</script>

<template>
  <button :class="{ active: ui.settingsSection === props.section }" @click="ui.settingsSection = props.section">
    {{ t(`settings.sections.${props.section}`) }}
  </button>
</template>

<style scoped>
button {
  text-align: left;
  border-color: transparent;
  background: transparent;
}

button.active {
  background: var(--bg-subtle);
  border-color: var(--border);
  font-weight: 600;
}
</style>
