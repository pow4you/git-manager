<script setup lang="ts">
// Element: one added or removed line, with its old and new numbers; outlined when picked.
import type { BlockLine } from "@/api";
import { type Card, useReview } from "./review";

defineProps<{ card: Card; line: BlockLine }>();
const r = useReview();
</script>

<template>
  <div
    class="line"
    :class="[line.kind === '+' ? 'l-add' : 'l-del', { sel: r.selected.get(card.key)?.has(line.id) }]"
    @click="r.clickLine(card, line, $event)"
    @pointerdown="r.dragLine($event, card, line)"
  >
    <span class="no">{{ line.oldNo ?? "" }}</span><span class="no">{{ line.newNo ?? "" }}</span
    ><span class="text">{{ line.kind }}{{ line.text }}</span>
  </div>
</template>

<style scoped>
.line {
  display: flex;
  white-space: pre;
  cursor: pointer;
}

.no {
  flex: none;
  width: 1.875rem;
  padding-right: var(--s5);
  text-align: right;
  color: var(--text-muted);
  user-select: none;
}

.text {
  padding: 0 var(--s5) 0 var(--s2);
}

.l-add {
  background: var(--diff-add);
}

.l-del {
  background: var(--diff-del);
}

.line.sel {
  outline: 0.0625rem solid var(--accent);
  outline-offset: -0.0625rem;
  background: color-mix(in srgb, var(--accent) 22%, transparent);
  cursor: grab;
}
</style>
