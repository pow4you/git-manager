<script setup lang="ts">
// Element: shows one Settings section.
import { t } from "@/i18n";
import type { SettingsSection } from "@/stores/ui";
import { useUiStore } from "@/stores/ui";

const props = defineProps<{ section: SettingsSection }>();
const ui = useUiStore();
</script>

<template>
  <button class="tab" :class="{ active: ui.settingsSection === props.section }" @click="ui.settingsSection = props.section">
    {{ t(`settings.sections.${props.section}`) }}
  </button>
</template>

<style scoped>
button {
  justify-content: flex-start;
}
</style>
