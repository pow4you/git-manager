<script setup lang="ts">
// Element: the facts of About, as label and value.
import { t } from "@/i18n";
import { useSettingsFormStore } from "@/stores/settingsForm";

const form = useSettingsFormStore();
</script>

<template>
  <dl v-if="form.about">
    <dt>{{ t("settings.about.version") }}</dt>
    <dd>{{ form.about.version }}</dd>
    <dt>{{ t("settings.about.git") }}</dt>
    <dd>{{ form.about.gitVersion }}</dd>
    <dt>{{ t("settings.about.configDir") }}</dt>
    <dd class="mono">{{ form.about.configDir }}</dd>
    <dt>{{ t("settings.about.logDir") }}</dt>
    <dd class="mono">{{ form.about.logDir }}</dd>
    <dt>{{ t("settings.about.undoLog") }}</dt>
    <dd><span class="mono">.git/git-manager/</span> {{ t("settings.about.undoLogWhere") }}</dd>
  </dl>
</template>

<style scoped>
dl {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: var(--s5) var(--s13);
}

dt {
  color: var(--text-muted);
}

dd {
  margin: 0;
  user-select: text;
  word-break: break-all;
}
</style>
