<script setup lang="ts">
// Box: a card's handle: the block's symbol, its kind, whether it is only part of the block (as
// small rounded tags), and its line counts.
import { computed } from "vue";
import { t } from "@/i18n";
import { type Card, KINDS, OUT, useReview } from "./review";

const props = defineProps<{ card: Card; col: number }>();
const r = useReview();
const unit = computed(() => r.unitOf(props.card));
const kind = computed(() => KINDS.find((k) => k === unit.value.kind));
const counts = computed(() => r.counts(props.card));
const TAG = "flex-none py-0 px-5 text-10 leading-[0.9375rem] rounded-[0.5rem] bg-bg-subtle border border-border text-muted";
</script>

<template>
  <div class="flex items-center gap-5 min-w-0 cursor-grab" @pointerdown="r.dragCard($event, card)">
    <span class="min-w-0 truncate font-mono font-semibold text-12">{{ unit.symbol }}</span>
    <span v-if="kind" :class="TAG">{{ t(`dialogs.review.kinds.${kind}`) }}</span>
    <span v-if="r.isPartial(card)" :class="TAG" :title="col === OUT ? t('dialogs.review.partInCommit') : t('dialogs.review.partElsewhere')">
      {{ t("dialogs.review.part") }}
    </span>
    <span class="flex-1" />
    <span class="flex-none text-10 font-mono"
      ><span class="text-ok">+{{ counts.added }}</span> <span class="text-danger">-{{ counts.removed }}</span></span
    >
  </div>
</template>
