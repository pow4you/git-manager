<script setup lang="ts">
// Element: Move to... another column, a new branch, or off every branch.
import { computed } from "vue";
import { t } from "@/i18n";
import { type MoveTarget, useResplit } from "./resplit";

const props = defineProps<{ hash: string; from: Exclude<MoveTarget, "new"> }>();
const r = useResplit();
const others = computed(() => r.columns.filter((x) => x.id !== props.from));

function onChange(e: Event) {
  const v = (e.target as HTMLSelectElement).value;
  r.moveTo(props.hash, v === "out" || v === "new" ? v : Number(v));
}
</script>

<template>
  <select class="move" :value="''" @change="onChange">
    <option value="" disabled>{{ t("dialogs.resplit.moveTo") }}</option>
    <option v-for="col in others" :key="col.id" :value="col.id">{{ col.name || t("dialogs.resplit.unnamed") }}</option>
    <option value="new">{{ t("dialogs.resplit.newBranch") }}</option>
    <option v-if="from !== 'out'" value="out">{{ t("dialogs.resplit.leaveOut") }}</option>
  </select>
</template>

<style scoped>
select {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.0625rem var(--s5);
}

.move {
  align-self: flex-start;
  max-width: 100%;
  font-size: var(--fs-xs);
}
</style>
