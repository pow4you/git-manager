<script setup lang="ts">
// Box: when it runs (when the drip-feed starts).
import { t } from "@/i18n";
import ScheduleRow from "./ScheduleRow.vue";
import { useSchedule } from "./schedule";

const s = useSchedule();
</script>

<template>
  <ScheduleRow label>
    <span>{{ s.mode === "drip" ? t("dialogs.schedule.start") : t("dialogs.schedule.at") }}</span>
    <input v-model="s.start" type="datetime-local" :disabled="s.busy" required />
  </ScheduleRow>
</template>
