<script setup lang="ts">
// Element: the files expected to conflict, and where to resolve them.
import { t } from "@/i18n";
import { useSettingsStore } from "@/stores/settings";
import { useSync } from "./sync";

const s = useSync();
const settings = useSettingsStore();
</script>

<template>
  <div class="warning">
    <p>{{ t("dialogs.sync.conflicts", { ide: settings.ideName }, s.d.conflicts.length) }}</p>
    <ul class="files">
      <li v-for="f in s.d.conflicts" :key="f" class="mono">{{ f }}</li>
    </ul>
  </div>
</template>

<style scoped>
.warning {
  padding: var(--s8) var(--s13);
  border-radius: var(--radius);
  background: var(--diff-del);
}

p {
  margin: 0 0 var(--s8);
}

.files {
  margin: 0;
  padding-left: var(--s21);
}
</style>
