<script setup lang="ts">
// Element: looks for installed IDEs again.
import { t } from "@/i18n";
import { useSettingsFormStore } from "@/stores/settingsForm";

const form = useSettingsFormStore();
</script>

<template>
  <button :disabled="form.scanning" :title="t('settings.ide.scanTitle')" @click="form.scan(true)">
    {{ form.scanning ? t("settings.ide.scanning") : t("settings.ide.scan") }}
  </button>
</template>
