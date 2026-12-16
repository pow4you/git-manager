<script setup lang="ts">
// Element: a line's code, highlighted once the grammar has run, plain until then. On a changed
// line, the words that changed are marked.
import { computed } from "vue";
import type { SectionName } from "@/composables/useDiff";
import { useDiff } from "@/composables/useDiff";
import { markRanges } from "@/inlineDiff";
import NoNewlineMark from "./NoNewlineMark.vue";

const props = defineProps<{ section: SectionName; hunk: number; index: number }>();
const diff = useDiff();

const key = computed(() => `${props.section}:${props.hunk}:${props.index}`);
const line = computed(() => diff.section(props.section)?.hunks[props.hunk]?.lines[props.index]);

const pieces = computed(() => {
  const tokens = diff.tokens.get(key.value) ?? [{ content: line.value?.text.replace(/\r$/, "") ?? "", style: "" }];
  return markRanges(tokens, diff.words.get(key.value) ?? []);
});
</script>

<template>
  <code class="code"
    ><span
      v-for="(p, n) in pieces"
      :key="n"
      :class="{ tok: p.style, changed: p.changed }"
      :style="p.style || undefined"
      >{{ p.content }}</span
    ><NoNewlineMark v-if="line?.noNewline"
  /></code>
</template>

<style scoped>
.code {
  white-space: pre;
  padding-right: var(--s13);
  font-family: inherit;
  user-select: text;
}

.tok {
  color: var(--light);
}

:root[data-theme="dark"] .tok {
  color: var(--dark);
}

/* The words that changed, a shade stronger than their line (which sets --word-bg). */
.changed {
  border-radius: 0.125rem;
  background: var(--word-bg);
}
</style>
