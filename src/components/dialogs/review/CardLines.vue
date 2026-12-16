<script setup lang="ts">
// Box: the block's lines (the first few until expanded). Lines of a block that can be split are
// picked by clicking (Shift for a range) and dragged.
import { computed } from "vue";
import CardLine from "./CardLine.vue";
import { type Card, useReview } from "./review";

const props = defineProps<{ card: Card }>();
const r = useReview();
const fixed = computed(() => r.unitOf(props.card).whole);
</script>

<template>
  <div class="lines" :class="{ whole: fixed }">
    <CardLine v-for="(l, k) in r.shownLines(card)" :key="l.id || k" :card="card" :line="l" />
  </div>
</template>

<style scoped>
.lines {
  margin: var(--s2) 0 0;
  overflow-x: auto;
  font-family: var(--mono);
  font-size: var(--fs-xs);
  line-height: 1.45;
  background: var(--bg-subtle);
  border-radius: var(--radius);
  padding: var(--s2) 0;
}

.lines.whole :deep(.line) {
  cursor: default;
}
</style>
