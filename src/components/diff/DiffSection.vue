<script setup lang="ts">
// Box: one section of the diff (not staged, staged, or the commit's change) and its hunks.
import type { SectionName } from "@/composables/useDiff";
import { useDiff } from "@/composables/useDiff";
import DiffHunk from "./hunk/DiffHunk.vue";
import SectionHead from "./SectionHead.vue";

const props = defineProps<{ name: SectionName }>();
const diff = useDiff();
</script>

<template>
  <div class="section">
    <SectionHead :name="props.name" />
    <DiffHunk
      v-for="(hunk, h) in diff.section(props.name)?.hunks ?? []"
      :key="hunk.id"
      :section="props.name"
      :index="h"
    />
  </div>
</template>
