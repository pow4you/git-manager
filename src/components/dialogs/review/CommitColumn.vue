<script setup lang="ts">
// Box: one commit: its head, its message, and its blocks.
import { t } from "@/i18n";
import ColumnHint from "../shared/ColumnHint.vue";
import BlockCard from "./BlockCard.vue";
import CommitHead from "./CommitHead.vue";
import PlanColumn from "./PlanColumn.vue";
import { type Group, useReview } from "./review";

defineProps<{ group: Group }>();
const r = useReview();
</script>

<template>
  <PlanColumn :target="group.id" :hint="t('dialogs.review.moveToCommit', { n: r.numberOf(group) })">
    <CommitHead :group="group" />
    <input
      v-model="group.summary"
      class="summary"
      :placeholder="t('dialogs.review.summary')"
      :disabled="r.busy"
      :aria-label="t('dialogs.review.summaryAria')"
      @input="r.edited(group)"
    />
    <textarea
      v-model="group.description"
      rows="3"
      :placeholder="t('dialogs.review.description')"
      :disabled="r.busy"
      :aria-label="t('dialogs.review.descriptionAria')"
      @input="r.edited(group)"
    />
    <ColumnHint v-if="!group.cards.length">{{ t("dialogs.review.empty") }}</ColumnHint>
    <BlockCard v-for="card in r.sorted(group.cards)" :key="card.key" :card="card" :col="group.id" />
  </PlanColumn>
</template>

<style scoped>
.summary,
textarea {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: var(--s5) var(--s5);
  resize: vertical;
  user-select: text;
}

.summary {
  font-weight: 600;
}

textarea {
  font-size: var(--fs-sm);
  field-sizing: content;
  min-height: 3lh;
  max-height: 11lh;
  overflow-y: auto;
}
</style>
