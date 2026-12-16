<script setup lang="ts">
// Element: Move to... another column, a new branch, or off every branch.
import { computed } from "vue";
import { t } from "@/i18n";
import Select from "@/components/ui/Select.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import { type MoveTarget, useResplit } from "./resplit";

const props = defineProps<{ hash: string; from: Exclude<MoveTarget, "new"> }>();
const r = useResplit();
const others = computed(() => r.columns.filter((x) => x.id !== props.from));

function onChange(v: string) {
  r.moveTo(props.hash, v === "out" || v === "new" ? v : Number(v));
}
</script>

<template>
  <!-- Always shows "Move to...": choosing moves the commit, it does not change this. -->
  <Select class="self-start max-w-full py-px px-5 text-10" model-value="" @update:model-value="onChange">
    <SelectOption value="" disabled>{{ t("dialogs.resplit.moveTo") }}</SelectOption>
    <SelectOption v-for="col in others" :key="col.id" :value="String(col.id)">{{ col.name || t("dialogs.resplit.unnamed") }}</SelectOption>
    <SelectOption value="new">{{ t("dialogs.resplit.newBranch") }}</SelectOption>
    <SelectOption v-if="from !== 'out'" value="out">{{ t("dialogs.resplit.leaveOut") }}</SelectOption>
  </Select>
</template>
