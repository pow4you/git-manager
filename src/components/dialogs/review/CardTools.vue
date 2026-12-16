<script setup lang="ts">
// Box: Move to... (the card or its picked lines), Clear selection, and All lines or Fewer lines.
import { computed } from "vue";
import { t } from "@/i18n";
import CardMoveSelect from "./CardMoveSelect.vue";
import MiniButton from "./MiniButton.vue";
import { COLLAPSED_LINES, type Card, OUT, useReview } from "./review";

const props = defineProps<{ card: Card; col: number }>();
const r = useReview();
const picked = computed(() => r.selected.get(props.card.key)?.size ?? 0);
const total = computed(() => r.linesOf(props.card).length);
const open = computed(() => r.expanded.has(props.card.key));
const more = computed(() => r.unitOf(props.card).moreLines);
</script>

<template>
  <div class="flex gap-5 items-center">
    <CardMoveSelect :card="card" :col="col" />
    <MiniButton v-if="picked" @click="r.clearSelection(card.key)">{{ t("dialogs.review.clearSelection") }}</MiniButton>
    <span class="flex-1" />
    <MiniButton v-if="total > COLLAPSED_LINES" @click="r.toggleExpanded(card.key)">
      {{ open ? t("dialogs.review.fewerLines") : t("dialogs.review.allLines", { n: total }) }}
    </MiniButton>
    <span v-if="col !== OUT && more && open" class="text-12 text-muted">{{ t("dialogs.review.moreNotShown", { n: more }) }}</span>
  </div>
</template>
