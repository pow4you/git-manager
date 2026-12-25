<script setup lang="ts">
// Box: lines of code or of a diff in a dialog, as DiffView shows them: colours over the whole width,
// syntax colours, and the words that changed marked. Goes in a box that scrolls and sets the text size;
// line numbers and signs stay at its left edge. That box sets --code-bg when it is not on the plain background. A
// column of numbers is there only when a line has one. `marks` are words to mark besides those that
// changed; `rowClass` and the events are for lines that can be picked.
import { computed } from "vue";
import type { CodeLine } from "@/codeLines";
import { useCodeLines } from "@/composables/useCodeLines";
import type { Ranges } from "@/inlineDiff";
import CodeText from "./line/CodeText.vue";
import { LINE_KINDS } from "./line/kinds";

const props = defineProps<{ lines: CodeLine[]; marks?: Map<number, Ranges>; rowClass?: (index: number) => string }>();
const emit = defineEmits<{ press: [index: number, e: PointerEvent]; pick: [index: number, e: MouseEvent] }>();

const { tokens, words } = useCodeLines(() => props.lines);

/** The widest number of a column, in characters; 0 without the column. */
const widest = (key: "oldNo" | "newNo") => props.lines.reduce((w, l) => Math.max(w, l[key] ? String(l[key]).length : 0), 0);
const columns = computed(() => ({ oldNo: widest("oldNo"), newNo: widest("newNo") }));
const signs = computed(() => props.lines.reduce((w, l) => Math.max(w, (l.sign ?? l.kind ?? "").trim().length), 0));
const signOf = (l: CodeLine) => (l.sign ?? l.kind ?? "").padEnd(signs.value);
/** What scrolls passes under this, so it has the line's colour over a solid ground. The
 * shadow covers the part of a pixel that a scaled page leaves free beside it. */
const EDGE = "sticky left-0 flex flex-none pl-8 bg-(--code-bg,var(--bg)) bg-[linear-gradient(var(--line-bg,transparent),var(--line-bg,transparent))] text-muted select-none [box-shadow:-0.125rem_0_0_var(--code-bg,var(--bg))]";
</script>

<template>
  <div class="w-max min-w-full font-mono leading-[var(--h-line)]">
    <div
      v-for="(l, i) in lines"
      :key="i"
      class="flex whitespace-pre"
      :class="[l.kind && LINE_KINDS[l.kind]?.line, rowClass?.(i)]"
      @click="emit('pick', i, $event)"
      @pointerdown="emit('press', i, $event)"
    >
      <span v-if="l.kind === null" class="sticky left-0 px-8 text-muted">{{ l.text || " " }}</span>
      <template v-else>
        <span :class="[EDGE, LINE_KINDS[l.kind]?.strip]">
          <span v-if="columns.oldNo" class="pr-5 text-right" :style="{ width: `calc(${columns.oldNo}ch + var(--s5))` }">{{ l.oldNo ?? "" }}</span>
          <span v-if="columns.newNo" class="pr-5 text-right" :style="{ width: `calc(${columns.newNo}ch + var(--s5))` }">{{ l.newNo ?? "" }}</span>
          <span v-if="signs" class="pr-5">{{ signOf(l) }}</span>
        </span>
        <code class="pr-13 font-[family-name:inherit]"><CodeText :text="l.text || ' '" :tokens="tokens.get(i)" :words="marks?.get(i) ?? words.get(i)" /></code>
      </template>
    </div>
  </div>
</template>
