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
  gap: var(--s8);
  padding: var(--s3) var(--s5);
  background: var(--bg-subtle);
  border-bottom: 0.0625rem solid var(--border);
}

.hunk-head.readonly {
  padding-left: var(--s8);
}

.header {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
