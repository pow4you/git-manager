<script setup lang="ts">
// Element: opens this repository in the IDE that applies, to check it works.
import { t } from "@/i18n";
import { useSettingsFormStore } from "@/stores/settingsForm";

const form = useSettingsFormStore();
</script>

<template>
  <button :disabled="form.testing || !form.effective" @click="form.testIde">
    {{
      form.testing
        ? t("settings.ide.opening")
        : t("settings.ide.test", { repo: form.repoName, ide: form.effective?.name ?? "..." })
    }}
  </button>
</template>
