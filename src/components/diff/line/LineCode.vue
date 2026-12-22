<script setup lang="ts">
// Element: a line's code, highlighted once the grammar has run, plain until then. On a changed
// line, the words that changed are marked, a shade stronger than their line (which sets --word-bg).
// A long line wraps to the width of the pane instead of scrolling sideways: it keeps its
// indentation and breaks between words, or inside a word too long for a line. Of a very long
// one only the start is there, and how much is not.
import { computed } from "vue";
import type { SectionName } from "@/composables/useDiff";
import { useDiff } from "@/composables/useDiff";
import { t } from "@/i18n";
import { markRanges } from "@/inlineDiff";
import NoNewlineMark from "./NoNewlineMark.vue";

const props = defineProps<{ section: SectionName; hunk: number; index: number }>();
const diff = useDiff();

const key = computed(() => `${props.section}:${props.hunk}:${props.index}`);
const line = computed(() => diff.section(props.section)?.hunks[props.hunk]?.lines[props.index]);

// Apart, so that a line is drawn again only when its own colours or words change.
const tokens = computed(() => diff.tokens.get(key.value));
const words = computed(() => diff.words.get(key.value));
const pieces = computed(() =>
  markRanges(tokens.value ?? [{ content: line.value?.text.replace(/\r$/, "") ?? "", style: "" }], words.value ?? []),
);
</script>

<template>
  <code class="min-w-0 pr-13 font-[family-name:inherit] whitespace-pre-wrap [overflow-wrap:anywhere] select-text"
    ><span
      v-for="(p, n) in pieces"
      :key="n"
      :class="[
        p.style && 'text-(--light) [:root[data-theme=dark]_&]:text-(--dark)',
        p.changed && 'rounded-[0.125rem] bg-(--word-bg)',
      ]"
      :style="p.style || undefined"
      >{{ p.content }}</span
    ><span v-if="line?.cut" class="italic text-muted">{{ " " + t("diff.lineCut", { n: line.cut.toLocaleString() }) }}</span
    ><NoNewlineMark v-if="line?.noNewline"
  /></code>
</template>
