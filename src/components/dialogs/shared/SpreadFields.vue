<script setup lang="ts">
// Box: the dates, weekdays and hours of a spread window (see spread.ts).
import { weekdayName } from "@/format";
import { t } from "@/i18n";
import { DAY_ORDER, type SpreadWindow } from "@/spread";

defineProps<{ disabled?: boolean }>();

const INPUT = "py-2 px-5 font-[family-name:inherit] text-[length:inherit] leading-[inherit] text-inherit bg-bg border border-border rounded-8";
const LABEL = "inline-flex items-center gap-5";
const win = defineModel<SpreadWindow>({ required: true });
</script>

<template>
  <div class="flex flex-wrap items-center gap-y-8 gap-x-13">
    <label :class="LABEL">{{ t("dialogs.spread.from") }} <input v-model="win.fromDate" type="date" :class="INPUT" :disabled="disabled" /></label>
    <label :class="LABEL">{{ t("dialogs.spread.to") }} <input v-model="win.toDate" type="date" :class="INPUT" :disabled="disabled" /></label>
    <span class="inline-flex gap-5">
      <label v-for="d in DAY_ORDER" :key="d" :class="[LABEL, 'text-12']"
        ><input v-model="win.weekdays[d]" type="checkbox" :class="INPUT" :disabled="disabled" />{{ weekdayName(d) }}</label
      >
    </span>
    <label :class="LABEL">{{ t("dialogs.spread.between") }} <input v-model.number="win.hourFrom" type="number" min="0" max="23" class="w-[3.25rem]" :class="INPUT" :disabled="disabled" />:00</label>
    <label :class="LABEL">{{ t("dialogs.spread.and") }} <input v-model.number="win.hourTo" type="number" min="1" max="24" class="w-[3.25rem]" :class="INPUT" :disabled="disabled" />:00</label>
  </div>
</template>
