<script setup lang="ts">
// Box: a drip-feed of one commit a day at a time, weekends skipped or not.
import { t } from "@/i18n";
import ChoiceLabel from "../shared/ChoiceLabel.vue";
import ScheduleRow from "./ScheduleRow.vue";
import { useSchedule } from "./schedule";

const s = useSchedule();
</script>

<template>
  <ScheduleRow>
    <ChoiceLabel><input v-model="s.spacing" type="radio" value="daily" /> {{ t("dialogs.schedule.daily") }}</ChoiceLabel>
    <input v-model="s.dailyAt" type="time" :disabled="s.spacing !== 'daily'" />
    <ChoiceLabel>
      <input v-model="s.skipWeekends" type="checkbox" :disabled="s.spacing !== 'daily'" /> {{ t("dialogs.schedule.skipWeekends") }}
    </ChoiceLabel>
  </ScheduleRow>
</template>
