<script setup lang="ts">
// Element: the branch a commit goes on, or a new branch named after it.
import { t } from "@/i18n";
import { type Group, useReview } from "./review";

const props = defineProps<{ group: Group }>();
const r = useReview();

function onChange(e: Event) {
  const el = e.target as HTMLSelectElement;
  const v = el.value;
  el.value = String(props.group.lane);
  void r.setLane(props.group, v);
}
</script>

<template>
  <select class="move" :value="String(group.lane)" :disabled="r.busy" :title="t('dialogs.review.laneTitle')" @change="onChange">
    <option v-for="l in r.shownLanes" :key="l.id" :value="String(l.id)">{{ l.branch }}</option>
    <option value="new">{{ t("dialogs.review.newBranch") }}</option>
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
  font-size: var(--fs-xs);
  max-width: 12.5rem;
}
</style>
