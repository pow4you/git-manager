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
  display: grid;
  grid-template-columns: 1.5rem 2.5rem 2.5rem 0.875rem 1fr;
  font-family: var(--mono);
  font-size: 0.75rem;
  line-height: 1.125rem;
}

.line.add {
  background: var(--diff-add);
}

.line.del {
  background: var(--diff-del);
}

.line.picking {
  background: var(--bg-selected);
}
</style>
