<script setup lang="ts">
// Element: one theme of the switch; saved at once.
import type { Settings } from "@/api";
import { t } from "@/i18n";
import { useSettingsStore } from "@/stores/settings";
import { useSettingsFormStore } from "@/stores/settingsForm";

const props = defineProps<{ theme: Settings["theme"] }>();
const form = useSettingsFormStore();
const settings = useSettingsStore();
</script>

<template>
  <button
    role="radio"
    :aria-checked="settings.values.theme === props.theme"
    class="tab"
    :class="{ active: settings.values.theme === props.theme }"
    @click="form.update({ theme: props.theme })"
  >
    {{ t(`settings.general.themes.${props.theme}`) }}
  </button>
</template>

<style scoped>
button {
  padding: var(--s2) var(--s13);
}
</style>
