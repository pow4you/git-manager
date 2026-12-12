<script setup lang="ts">
// Box: a hunk's head: the box that stages or unstages all of it, and git's @@ line.
import type { SectionName } from "@/composables/useDiff";
import { useDiff } from "@/composables/useDiff";
import HunkCheck from "./HunkCheck.vue";

const props = defineProps<{ section: SectionName; index: number }>();
const diff = useDiff();
</script>

<template>
  <div class="hunk-head" :class="{ readonly: diff.readonly }">
    <HunkCheck :section="props.section" :index="props.index" />
    <span class="mono muted header">{{ diff.section(props.section)?.hunks[props.index]?.header }}</span>
  </div>
</template>

<style scoped>
.hunk-head {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.1875rem 0.375rem;
  background: var(--bg-subtle);
  border-bottom: 0.0625rem solid var(--border);
}

.hunk-head.readonly {
  padding-left: 0.625rem;
}

.header {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
