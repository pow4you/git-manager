<script setup lang="ts">
// Element: Move to... another commit, a new commit, or (from a commit) back to uncommitted; the
// picked lines only, when there are some.
import { computed } from "vue";
import { t } from "@/i18n";
import Select from "@/components/ui/Select.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import { type Card, OUT, useReview } from "./review";

const props = defineProps<{ card: Card; col: number }>();
const r = useReview();
const picked = computed(() => r.selected.get(props.card.key)?.size ?? 0);
const targets = computed(() => r.ordered.filter((x) => x.id !== props.col));
</script>

<template>
  <!-- Always shows "Move to...": choosing moves the card, it does not change this. -->
  <Select class="max-w-[12.5rem] py-px px-5 text-10" model-value="" :disabled="r.busy" @update:model-value="(v: string) => r.moveCard(card, v)">
    <SelectOption value="" disabled>{{ picked ? t("dialogs.review.moveLinesTo", { n: picked }) : t("dialogs.review.moveTo") }}</SelectOption>
    <SelectOption v-for="o in targets" :key="o.id" :value="String(o.id)">{{ r.numberOf(o) }}. {{ o.summary || t("dialogs.review.noMessage") }}</SelectOption>
    <SelectOption value="new">{{ t("dialogs.review.newCommit") }}</SelectOption>
    <SelectOption v-if="col !== OUT" :value="String(OUT)">{{ t("dialogs.review.leaveUncommitted") }}</SelectOption>
  </Select>
</template>
