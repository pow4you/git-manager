<script setup lang="ts">
// Box: a drip-feed spaced by a fixed interval in minutes or hours.
import { t } from "@/i18n";
import ChoiceLabel from "../shared/ChoiceLabel.vue";
import ScheduleRow from "./ScheduleRow.vue";
import { useSchedule } from "./schedule";

const s = useSchedule();
</script>

<template>
  <ScheduleRow>
    <ChoiceLabel><input v-model="s.spacing" type="radio" value="interval" /> {{ t("dialogs.schedule.every") }}</ChoiceLabel>
    <input v-model.number="s.every" type="number" min="1" class="num" :disabled="s.spacing !== 'interval'" />
    <select v-model="s.unit" :disabled="s.spacing !== 'interval'">
      <option value="minutes">{{ t("dialogs.schedule.minutes") }}</option>
      <option value="hours">{{ t("dialogs.schedule.hours") }}</option>
    </select>
  </ScheduleRow>
</template>

<style scoped>
.num {
  width: 4rem;
}
</style>
