<script setup lang="ts">
// Box: the dates, weekdays and hours of a spread window (see spread.ts).
import { t } from "@/i18n";
import { DAY_ORDER, DAYS, type SpreadWindow } from "@/spread";

defineProps<{ disabled?: boolean }>();
const win = defineModel<SpreadWindow>({ required: true });
</script>

<template>
  <div class="spread-fields">
    <label>{{ t("dialogs.spread.from") }} <input v-model="win.fromDate" type="date" :disabled="disabled" /></label>
    <label>{{ t("dialogs.spread.to") }} <input v-model="win.toDate" type="date" :disabled="disabled" /></label>
    <span class="days">
      <label v-for="d in DAY_ORDER" :key="d" class="day"
        ><input v-model="win.weekdays[d]" type="checkbox" :disabled="disabled" />{{ t(`time.dayNames.${DAYS[d]}`) }}</label
      >
    </span>
    <label>{{ t("dialogs.spread.between") }} <input v-model.number="win.hourFrom" type="number" min="0" max="23" class="num" :disabled="disabled" />:00</label>
    <label>{{ t("dialogs.spread.and") }} <input v-model.number="win.hourTo" type="number" min="1" max="24" class="num" :disabled="disabled" />:00</label>
  </div>
</template>

<style scoped>
.spread-fields {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--s8) var(--s13);
}

label {
  display: inline-flex;
  align-items: center;
  gap: var(--s5);
}

.days {
  display: inline-flex;
  gap: var(--s5);
}

.day {
  font-size: var(--fs-sm);
}

input {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: var(--s2) var(--s5);
}

.num {
  width: 3.25rem;
}
</style>
