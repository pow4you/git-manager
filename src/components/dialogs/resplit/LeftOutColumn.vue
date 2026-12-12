<script setup lang="ts">
// Box: the commits that go on no new branch.
import { t } from "@/i18n";
import ColumnHint from "../shared/ColumnHint.vue";
import ColumnTitle from "../shared/ColumnTitle.vue";
import BoardColumn from "./BoardColumn.vue";
import CommitCard from "./CommitCard.vue";
import { useResplit } from "./resplit";

const r = useResplit();
</script>

<template>
  <BoardColumn target="out" :hint="t('dialogs.resplit.leaveOut')">
    <ColumnTitle>{{ t("dialogs.resplit.leftOut") }}</ColumnTitle>
    <ColumnHint v-if="!r.unassigned.length">{{ t("dialogs.resplit.leftOutHint") }}</ColumnHint>
    <CommitCard v-for="c in r.unassigned" :key="c.hash" :commit="c" from="out" />
  </BoardColumn>
</template>

