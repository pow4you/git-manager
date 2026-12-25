<script setup lang="ts">
// Element: a branch's name as the graph shows it: a pill in the colour of its lane, or in the
// theme's accent colour while the graph does not show the branch. As big as the text around it.
import { computed } from "vue";
import { laneColor } from "@/components/history/graph/geometry";
import { useHistoryVM } from "@/viewmodels/history";

const props = defineProps<{ name: string }>();
const history = useHistoryVM();

const color = computed(() => {
  const at = history.graph?.rows.find((r) => r.refs.some((l) => (l.kind === "head" || l.kind === "local") && !l.folded && l.name === props.name));
  return at ? laneColor(at.col) : "var(--accent)";
});
</script>

<template>
  <span
    class="branch-pill inline-block max-w-full truncate align-bottom px-13 border border-[var(--c)] rounded-full bg-[color-mix(in_srgb,var(--c)_14%,var(--bg))] text-fg"
    :style="{ '--c': color }"
    :title="name"
    >{{ name }}</span
  >
</template>
