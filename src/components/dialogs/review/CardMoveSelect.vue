<script setup lang="ts">
// Element: Move to... another commit, a new commit, or (from a commit) back to uncommitted; the
// picked lines only, when there are some.
import { computed } from "vue";
import { t } from "@/i18n";
import { type Card, OUT, useReview } from "./review";

const props = defineProps<{ card: Card; col: number }>();
const r = useReview();
const picked = computed(() => r.selected.get(props.card.key)?.size ?? 0);
const targets = computed(() => r.ordered.filter((x) => x.id !== props.col));

function onChange(e: Event) {
  const el = e.target as HTMLSelectElement;
  const v = el.value;
  el.value = "";
  r.moveCard(props.card, v);
}
</script>

<template>
  <select class="move" :value="''" :disabled="r.busy" @change="onChange">
    <option value="" disabled>{{ picked ? t("dialogs.review.moveLinesTo", { n: picked }) : t("dialogs.review.moveTo") }}</option>
    <option v-for="o in targets" :key="o.id" :value="o.id">{{ r.numberOf(o) }}. {{ o.summary || t("dialogs.review.noMessage") }}</option>
    <option value="new">{{ t("dialogs.review.newCommit") }}</option>
    <option v-if="col !== OUT" :value="OUT">{{ t("dialogs.review.leaveUncommitted") }}</option>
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
