<script setup lang="ts">
// Box: the block's lines (the first few until expanded), as a diff. Lines of a block that can be split are picked by clicking (Shift for a range),
// outlined when picked, and dragged.
import { computed } from "vue";
import CodeLines from "@/components/diff/CodeLines.vue";
import { type Card, useReview } from "./review";

const props = defineProps<{ card: Card }>();
const r = useReview();
const fixed = computed(() => r.unitOf(props.card).whole);
const shown = computed(() => r.shownLines(props.card));
const lines = computed(() => shown.value.map((l) => ({ ...l, path: r.unitOf(props.card).path })));

function rowClass(i: number): string {
  if (r.selected.get(props.card.key)?.has(shown.value[i].id))
    return "outline outline-accent -outline-offset-1 [--line-bg:color-mix(in_srgb,var(--accent)_22%,transparent)]! cursor-grab";
  return fixed.value ? "cursor-default" : "cursor-pointer";
}
</script>

<template>
  <div class="mt-2 mx-0 mb-0 py-2 px-0 overflow-x-auto text-10 bg-bg-subtle [--code-bg:var(--bg-subtle)] rounded-8">
    <CodeLines :lines="lines" :row-class="rowClass" @pick="(i, e) => r.clickLine(card, shown[i], e)" @press="(i, e) => r.dragLine(e, card, shown[i])" />
  </div>
</template>
