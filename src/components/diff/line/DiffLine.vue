<script setup lang="ts">
// Box: one line of a hunk: the staging gutter, old and new line numbers, + or -, and the code.
// Double-click opens the file at the line.
import { computed } from "vue";
import type { SectionName } from "@/composables/useDiff";
import { useDiff } from "@/composables/useDiff";
import LineCode from "./LineCode.vue";
import LineGutter from "./LineGutter.vue";
import LineNo from "./LineNo.vue";
import LineSign from "./LineSign.vue";

const props = defineProps<{ section: SectionName; hunk: number; index: number }>();
const diff = useDiff();

const line = computed(() => diff.section(props.section)?.hunks[props.hunk]?.lines[props.index]);
const kind = computed(() => (line.value?.kind === "+" ? "add" : line.value?.kind === "-" ? "del" : "ctx"));
</script>

<template>
  <div
    v-if="line"
    class="line"
    :class="[kind, { picking: diff.picking(props.section, props.hunk, props.index) }]"
    @dblclick="diff.open(line.newNo ?? line.oldNo ?? undefined)"
  >
    <LineGutter :section="props.section" :hunk="props.hunk" :index="props.index" />
    <LineNo :n="line.oldNo" />
    <LineNo :n="line.newNo" />
    <LineSign :kind="line.kind" />
    <LineCode :section="props.section" :hunk="props.hunk" :index="props.index" />
  </div>
</template>

<style scoped>
.line {
  position: relative;
  display: grid;
  grid-template-columns: 1.5rem 2.5rem 2.5rem 0.875rem 1fr;
  font-family: var(--mono);
  font-size: var(--fs-sm);
  line-height: var(--h-line);
}

/* A strip on the left edge: solid for an added line, hatched for a removed one, so the two
 * differ by more than color. */
.line.add::before,
.line.del::before {
  content: "";
  position: absolute;
  inset: 0 auto 0 0;
  width: 0.1875rem;
}

.line.add {
  background: var(--diff-add);
  --word-bg: var(--diff-add-word);
}

.line.add::before {
  background: var(--ok);
}

.line.del {
  background: var(--diff-del);
  --word-bg: var(--diff-del-word);
}

/* Four stripes per line height (measured across the stripes: the height / 4 / √2), so each line's
 * hatching picks up where the one above left off. */
.line.del::before {
  --stripe: calc(var(--h-line) / 4 / 1.41421356 / 2);
  background: repeating-linear-gradient(
    -45deg,
    var(--danger) 0 var(--stripe),
    transparent var(--stripe) calc(var(--stripe) * 2)
  );
}

.line.picking {
  background: var(--bg-selected);
}
</style>
