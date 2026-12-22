<script setup lang="ts">
// Box: one section of the diff (not staged, staged, or the commit's change) and its hunks; Show
// more under the first part of a long one.
import type { SectionName } from "@/composables/useDiff";
import { useDiff } from "@/composables/useDiff";
import DiffHunk from "./hunk/DiffHunk.vue";
import SectionHead from "./SectionHead.vue";
import ShowMore from "./ShowMore.vue";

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
    <ShowMore v-if="diff.section(props.name)?.more" :left="diff.section(props.name)?.more ?? 0" />
  </div>
</template>
