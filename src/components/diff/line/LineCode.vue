<script setup lang="ts">
// Element: a line's code (CodeText), with the words that changed marked.
// A long line wraps to the width of the pane instead of scrolling sideways: it keeps its
// indentation and breaks between words, or inside a word too long for a line. Of a very long
// one only the start is there, and how much is not.
import { computed } from "vue";
import type { SectionName } from "@/composables/useDiff";
import { useDiff } from "@/composables/useDiff";
import { t } from "@/i18n";
import CodeText from "./CodeText.vue";
import NoNewlineMark from "./NoNewlineMark.vue";

const props = defineProps<{ section: SectionName; hunk: number; index: number }>();
const diff = useDiff();

const key = computed(() => `${props.section}:${props.hunk}:${props.index}`);
const line = computed(() => diff.section(props.section)?.hunks[props.hunk]?.lines[props.index]);

// Apart, so that a line is drawn again only when its own colours or words change.
const tokens = computed(() => diff.tokens.get(key.value));
const words = computed(() => diff.words.get(key.value));
</script>

<template>
  <code class="min-w-0 pr-13 font-[family-name:inherit] whitespace-pre-wrap [overflow-wrap:anywhere] select-text"
    ><CodeText :text="line?.text ?? ''" :tokens="tokens" :words="words"
    /><span v-if="line?.cut" class="italic text-muted">{{ " " + t("diff.lineCut", { n: line.cut.toLocaleString() }) }}</span
    ><NoNewlineMark v-if="line?.noNewline"
  /></code>
</template>
