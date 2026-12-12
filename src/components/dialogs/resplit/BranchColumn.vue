<script setup lang="ts">
// Box: one new branch: its name, its commits in order, and whether they apply.
import { computed } from "vue";
import { t } from "@/i18n";
import ColumnHint from "../shared/ColumnHint.vue";
import BoardColumn from "./BoardColumn.vue";
import ColumnHead from "./ColumnHead.vue";
import ColumnStatus from "./ColumnStatus.vue";
import CommitCard from "./CommitCard.vue";
import { type Column, useResplit } from "./resplit";

const props = defineProps<{ column: Column }>();
const r = useResplit();
const preview = computed(() => r.previews.get(props.column.id));
</script>

<template>
  <BoardColumn
    :target="column.id"
    :hint="t('dialogs.resplit.moveToBranch', { name: column.name.trim() || t('dialogs.resplit.thisBranch') })"
    :bad="!!(preview?.problem || preview?.conflict)"
  >
    <ColumnHead :column="column" />
    <ColumnHint v-if="!column.commits.length">{{ t("dialogs.resplit.empty") }}</ColumnHint>
    <CommitCard
      v-for="c in r.commitsOf(column)"
      :key="c.hash"
      :commit="c"
      :from="column.id"
      :conflict="preview?.conflict?.hash === c.hash"
    />
    <ColumnStatus :column="column" />
  </BoardColumn>
</template>
