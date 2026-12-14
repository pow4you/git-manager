<script setup lang="ts">
// Element: the step the conflict check expects to stop on, and its files.
import { t } from "@/i18n";
import { useSettingsStore } from "@/stores/settings";
import ConflictFiles from "../shared/ConflictFiles.vue";
import { useReshape } from "./reshape";

const r = useReshape();
const settings = useSettingsStore();
</script>

<template>
  <ConflictFiles
    v-if="r.stop"
    :message="t('dialogs.reshape.stops', { subject: r.stop.subject, ide: settings.ideName }, r.stop.files.length)"
    :files="r.stop.files"
  />
</template>
