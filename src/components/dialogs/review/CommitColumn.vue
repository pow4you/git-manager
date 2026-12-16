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
      class="font-semibold font-[family-name:inherit] text-[length:inherit] leading-[inherit] text-inherit bg-bg border border-border rounded-8 p-5 resize-y select-text"
      :placeholder="t('dialogs.review.summary')"
      :disabled="r.busy"
      :aria-label="t('dialogs.review.summaryAria')"
      @input="r.edited(group)"
    />
    <textarea
      v-model="group.description"
      class="font-[family-name:inherit] leading-[inherit] text-inherit bg-bg border border-border rounded-8 p-5 resize-y select-text text-12 [field-sizing:content] min-h-[3lh] max-h-[11lh] overflow-y-auto"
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
