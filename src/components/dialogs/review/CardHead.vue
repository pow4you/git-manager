<script setup lang="ts">
// Box: a card's handle: the block's symbol, its kind, whether it is only part of the block, and
// its line counts.
import { computed } from "vue";
import { t } from "@/i18n";
import KindTag from "./KindTag.vue";
import { type Card, KINDS, OUT, useReview } from "./review";

const props = defineProps<{ card: Card; col: number }>();
const r = useReview();
const unit = computed(() => r.unitOf(props.card));
const kind = computed(() => KINDS.find((k) => k === unit.value.kind));
const counts = computed(() => r.counts(props.card));
</script>

<template>
  <div class="card-head" @pointerdown="r.dragCard($event, card)">
    <span class="symbol">{{ unit.symbol }}</span>
    <KindTag v-if="kind">{{ t(`dialogs.review.kinds.${kind}`) }}</KindTag>
    <KindTag v-if="r.isPartial(card)" :title="col === OUT ? t('dialogs.review.partInCommit') : t('dialogs.review.partElsewhere')">
      {{ t("dialogs.review.part") }}
    </KindTag>
    <span class="spacer" />
    <span class="count"
      ><span class="add">+{{ counts.added }}</span> <span class="del">-{{ counts.removed }}</span></span
    >
  </div>
</template>

<style scoped>
.card-head {
  display: flex;
  align-items: center;
  gap: var(--s5);
  min-width: 0;
  cursor: grab;
}

.symbol {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-family: var(--mono);
  font-weight: 600;
  font-size: var(--fs-sm);
}

.spacer {
  flex: 1;
}

.count {
  flex: none;
  font-size: var(--fs-xs);
  font-family: var(--mono);
}

.add {
  color: var(--ok);
}

.del {
  color: var(--danger);
}
</style>
