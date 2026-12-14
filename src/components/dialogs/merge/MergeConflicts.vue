<script setup lang="ts">
// Element: the files expected to conflict, and where they can be resolved.
import { computed } from "vue";
import { t } from "@/i18n";
import { useSettingsStore } from "@/stores/settings";
import ConflictFiles from "../shared/ConflictFiles.vue";
import { useMerge } from "./merge";

const m = useMerge();
const settings = useSettingsStore();
const message = computed(() => {
  const p = m.preview;
  if (!p) return "";
  return p.targetCheckedOut
    ? t("dialogs.merge.conflictsHere", { ide: settings.ideName }, p.conflicts.length)
    : t("dialogs.merge.conflictsElsewhere", { target: m.target }, p.conflicts.length);
});
</script>

<template>
  <ConflictFiles v-if="m.preview" :message="message" :files="m.preview.conflicts" />
</template>
