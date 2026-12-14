<script setup lang="ts">
// Box: one hunk: its head, then its lines.
import type { SectionName } from "@/composables/useDiff";
import { useDiff } from "@/composables/useDiff";
import DiffLine from "../line/DiffLine.vue";
import HunkHead from "./HunkHead.vue";

const props = defineProps<{ section: SectionName; index: number }>();
const diff = useDiff();
</script>

<template>
  <div class="hunk">
    <HunkHead :section="props.section" :index="props.index" />
    <DiffLine
      v-for="(_, i) in diff.section(props.section)?.hunks[props.index]?.lines ?? []"
      :key="i"
      :section="props.section"
      :hunk="props.index"
      :index="i"
    />
  </div>
</template>

<style scoped>
.hunk {
  margin: var(--s8) var(--s13) 0;
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  overflow-x: auto;
  overflow-y: hidden;
}
</style>
