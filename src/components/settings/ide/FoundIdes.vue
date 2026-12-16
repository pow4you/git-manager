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
  padding: var(--s3) var(--s13) var(--s3) 0;
  vertical-align: top;
}

.path {
  font-size: var(--fs-sm);
  word-break: break-all;
}
</style>
