<script setup lang="ts">
// Box: one block (or part of one) in a column: its head, its file (folder muted, and its label
// when that says more than its symbol), why it is there, what it misses, its lines, and its
// tools. Yellow when it will not build where it is.
import { computed } from "vue";
import CardHead from "./CardHead.vue";
import CardLines from "./CardLines.vue";
import CardTools from "./CardTools.vue";
import { type Card, fileName, folder, useReview } from "./review";

const props = defineProps<{ card: Card; col: number }>();
const r = useReview();
const unit = computed(() => r.unitOf(props.card));
const reason = computed(() => r.reasonFor(props.card, props.col));
const warning = computed(() => r.warning(props.card, props.col));
</script>

<template>
  <article class="card flex-none flex flex-col gap-3 py-5 px-8 bg-bg border rounded-8" :class="warning ? 'border-warn' : 'border-border'">
    <CardHead :card="card" :col="col" />
    <div class="min-w-0 truncate text-12" :title="unit.path">
      <span class="text-muted">{{ folder(unit.path) }}</span>{{ fileName(unit.path)
      }}<span v-if="unit.label !== unit.symbol" class="text-muted"> · {{ unit.label }}</span>
    </div>
    <div v-if="reason" class="reason text-12 text-muted">{{ reason }}</div>
    <div v-if="warning" class="text-12 text-warn">{{ warning }}</div>
    <CardLines v-if="r.linesOf(card).length" :card="card" />
    <CardTools :card="card" :col="col" />
  </article>
</template>
