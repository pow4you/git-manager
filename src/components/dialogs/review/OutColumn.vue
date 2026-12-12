<script setup lang="ts">
// Box: the changes that go in no commit.
import { t } from "@/i18n";
import ColumnHint from "../shared/ColumnHint.vue";
import ColumnTitle from "../shared/ColumnTitle.vue";
import BlockCard from "./BlockCard.vue";
import PlanColumn from "./PlanColumn.vue";
import { OUT, useReview } from "./review";

const r = useReview();
</script>

<template>
  <PlanColumn :target="OUT" :hint="t('dialogs.review.leaveUncommitted')">
    <ColumnTitle>{{ t("dialogs.review.leftUncommitted") }}</ColumnTitle>
    <ColumnHint v-if="!r.outCards.length">{{ t("dialogs.review.outHint") }}</ColumnHint>
    <BlockCard v-for="card in r.sorted(r.outCards)" :key="card.key" :card="card" :col="OUT" />
  </PlanColumn>
</template>
