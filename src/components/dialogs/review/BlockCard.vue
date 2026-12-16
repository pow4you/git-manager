<script setup lang="ts">
// Box: one block (or part of one) in a column: its head, its file, why it is there, what it
// misses, its lines, and its tools. Yellow when it will not build where it is.
import { computed } from "vue";
import CardFile from "./CardFile.vue";
import CardHead from "./CardHead.vue";
import CardLines from "./CardLines.vue";
import CardTools from "./CardTools.vue";
import { type Card, useReview } from "./review";

const props = defineProps<{ card: Card; col: number }>();
const r = useReview();
const reason = computed(() => r.reasonFor(props.card, props.col));
const warning = computed(() => r.warning(props.card, props.col));
</script>

<template>
  <article class="card" :class="{ warn: warning }">
    <CardHead :card="card" :col="col" />
    <CardFile :card="card" />
    <div v-if="reason" class="reason">{{ reason }}</div>
    <div v-if="warning" class="warn-text">{{ warning }}</div>
    <CardLines v-if="r.linesOf(card).length" :card="card" />
    <CardTools :card="card" :col="col" />
  </article>
</template>

<style scoped>
.card {
  flex: 0 0 auto;
  display: flex;
  flex-direction: column;
  gap: var(--s3);
  padding: var(--s5) var(--s8);
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
}

.card.warn {
  border-color: var(--warn);
}

.reason {
  font-size: var(--fs-sm);
  color: var(--text-muted);
}

.warn-text {
  font-size: var(--fs-sm);
  color: var(--warn);
}
</style>
