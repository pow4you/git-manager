<script setup lang="ts">
// Element: the files expected to conflict, and where to resolve them.
import { t } from "@/i18n";
import { useSettingsStore } from "@/stores/settings";
import ConflictFiles from "../shared/ConflictFiles.vue";
import { useSync } from "./sync";

const s = useSync();
const settings = useSettingsStore();
</script>

<template>
  <ConflictFiles :message="t('dialogs.sync.conflicts', { ide: settings.ideName }, s.d.conflicts.length)" :files="s.d.conflicts" />
</template>
