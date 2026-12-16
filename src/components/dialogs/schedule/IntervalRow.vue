<script setup lang="ts">
// Box: a drip-feed spaced by a fixed interval in minutes or hours.
import { t } from "@/i18n";
import Select from "@/components/ui/Select.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import ChoiceLabel from "../shared/ChoiceLabel.vue";
import ScheduleRow from "./ScheduleRow.vue";
import { useSchedule } from "./schedule";

const s = useSchedule();
</script>

<template>
  <ScheduleRow>
    <ChoiceLabel><input v-model="s.spacing" type="radio" value="interval" /> {{ t("dialogs.schedule.every") }}</ChoiceLabel>
    <input v-model.number="s.every" type="number" min="1" class="num" :disabled="s.spacing !== 'interval'" />
    <Select v-model="s.unit" :disabled="s.spacing !== 'interval'">
      <SelectOption value="minutes">{{ t("dialogs.schedule.minutes") }}</SelectOption>
      <SelectOption value="hours">{{ t("dialogs.schedule.hours") }}</SelectOption>
    </Select>
  </ScheduleRow>
</template>

<style scoped>
.num {
  width: 4rem;
}
</style>
