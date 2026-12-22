<script setup lang="ts">
// Box: one line of a hunk: the staging gutter, old and new line numbers, + or -, and the code.
// Double-click opens the file at the line. In the gutter, a changed line has a small staging box,
// ticked in the staged section: press to pick the line, drag to pick several; letting go stages
// them (or unstages them in the staged section). The gutter is left out for a commit's file. A
// long line wraps (see LineCode); its numbers, sign and box stay on its first row.
import { CheckIcon } from "@lucide/vue";
import { computed } from "vue";
import { cn } from "@/cn";
import type { SectionName } from "@/composables/useDiff";
import { useDiff } from "@/composables/useDiff";
import LineCode from "./LineCode.vue";

const props = defineProps<{ section: SectionName; hunk: number; index: number }>();
const diff = useDiff();

const line = computed(() => diff.section(props.section)?.hunks[props.hunk]?.lines[props.index]);
const change = computed(() => line.value?.kind !== " ");
const staged = computed(() => props.section === "staged");

/** A strip on the left edge: solid for an added line, hatched for a removed one, so the two differ
 * by more than colour. The hatching has four stripes per line height (measured across the stripes:
 * the height / 4 / √2), so each line's picks up where the one above left off. A changed line also
 * sets --word-bg, the shade of the words that changed (see LineCode). */
const STRIP = "before:absolute before:inset-y-0 before:left-0 before:w-3";
const KIND = {
  "+": `add bg-diff-add [--word-bg:var(--diff-add-word)] ${STRIP} before:bg-ok`,
  "-": `del bg-diff-del [--word-bg:var(--diff-del-word)] ${STRIP} before:[--stripe:calc(var(--h-line)/4/1.41421356/2)] before:bg-[repeating-linear-gradient(-45deg,var(--danger)_0_var(--stripe),transparent_var(--stripe)_calc(var(--stripe)*2))]`,
} as Record<string, string>;

const lineClass = computed(() =>
  cn(
    "line relative grid",
    diff.readonly ? "grid-cols-[2.5rem_2.5rem_0.875rem_1fr]" : "grid-cols-[1.5rem_2.5rem_2.5rem_0.875rem_1fr]",
    "font-mono text-12 leading-[var(--h-line)]",
    // Lines out of view are not laid out: a long diff has thousands.
    "[content-visibility:auto] [contain-intrinsic-block-size:auto_var(--h-line)]",
    KIND[line.value?.kind ?? " "] ?? "ctx",
    diff.picking(props.section, props.hunk, props.index) && "picking bg-bg-selected",
  ),
);
</script>

<template>
  <div v-if="line" :class="lineClass" @dblclick="diff.open(line.newNo ?? line.oldNo ?? undefined)">
    <span
      v-if="!diff.readonly"
      class="gutter flex items-start justify-center"
      :class="change && 'group/gutter cursor-pointer'"
      @mousedown="change && diff.gutterDown($event, props.section, props.hunk, props.index)"
      @mouseenter="diff.gutterEnter(props.section, props.hunk, props.index)"
    >
      <span
        v-if="change"
        class="flex flex-none items-center justify-center size-[0.75rem] mt-[calc((var(--h-line)-0.75rem)/2)] border-[0.09375rem] rounded-[0.1875rem]"
        :class="staged ? 'bg-accent border-accent text-accent-contrast' : 'bg-bg border-muted group-hover/gutter:border-accent'"
        ><CheckIcon v-if="staged" :size="10" :stroke-width="3.5"
      /></span>
    </span>
    <span class="pr-5 text-right text-muted select-none">{{ line.oldNo ?? "" }}</span>
    <span class="pr-5 text-right text-muted select-none">{{ line.newNo ?? "" }}</span>
    <span class="text-muted select-none">{{ line.kind === " " ? "" : line.kind }}</span>
    <LineCode :section="props.section" :hunk="props.hunk" :index="props.index" />
  </div>
</template>
