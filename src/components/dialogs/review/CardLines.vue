<script setup lang="ts">
// Box: the block's lines (the first few until expanded), each added or removed line with its old
// and new numbers. Lines of a block that can be split are picked by clicking (Shift for a range),
// outlined when picked, and dragged.
import { computed } from "vue";
import { type Card, useReview } from "./review";

const props = defineProps<{ card: Card }>();
const r = useReview();
const fixed = computed(() => r.unitOf(props.card).whole);
const NO = "flex-none w-[1.875rem] pr-5 text-right text-muted select-none";
</script>

<template>
  <div class="mt-2 mx-0 mb-0 py-2 px-0 overflow-x-auto font-mono text-10 leading-[1.45] bg-bg-subtle rounded-8">
    <div
      v-for="(l, k) in r.shownLines(card)"
      :key="l.id || k"
      class="flex whitespace-pre"
      :class="
        r.selected.get(card.key)?.has(l.id)
          ? 'outline outline-accent -outline-offset-1 bg-[color-mix(in_srgb,var(--accent)_22%,transparent)] cursor-grab'
          : [l.kind === '+' ? 'bg-diff-add' : 'bg-diff-del', fixed ? 'cursor-default' : 'cursor-pointer']
      "
      @click="r.clickLine(card, l, $event)"
      @pointerdown="r.dragLine($event, card, l)"
    >
      <span :class="NO">{{ l.oldNo ?? "" }}</span><span :class="NO">{{ l.newNo ?? "" }}</span
      ><span class="py-0 pr-5 pl-2">{{ l.kind }}{{ l.text }}</span>
    </div>
  </div>
</template>
