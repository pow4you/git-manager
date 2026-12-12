<script setup lang="ts">
// Element: the IDEs found on this computer, with version and path.
import { t } from "@/i18n";
import { useSettingsFormStore } from "@/stores/settingsForm";

const form = useSettingsFormStore();
</script>

<template>
  <table class="found">
    <tr v-for="i in form.ides" :key="i.id">
      <td>{{ i.name }}</td>
      <td class="muted">{{ i.version ?? "" }}</td>
      <td class="mono muted path" :title="i.path">{{ i.path }}</td>
    </tr>
    <tr v-if="!form.ides.length && !form.scanning">
      <td class="muted">{{ t("settings.ide.noneSupported") }}</td>
    </tr>
  </table>
</template>

<style scoped>
.found {
  border-collapse: collapse;
  width: 100%;
}

td {
  padding: 0.1875rem 0.75rem 0.1875rem 0;
  vertical-align: top;
}

.path {
  font-size: 0.75rem;
  word-break: break-all;
}
</style>
