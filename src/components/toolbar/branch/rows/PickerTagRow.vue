<script setup lang="ts">
// Box: a tag in the branch picker: its name and age. Picking it checks it out without a branch.
import { TagIcon } from "lucide-vue-next";
import type { Tag } from "@/api";
import { relativeTime } from "@/api";
import MatchText from "@/components/ui/MatchText.vue";
import PickerRow from "./PickerRow.vue";

defineProps<{ tag: Tag; depth: number; positions: readonly number[]; active: boolean }>();
</script>

<template>
  <PickerRow :depth="depth" :active="active" :title="`git switch --detach ${tag.name}`">
    <TagIcon class="lead" :size="13" aria-hidden="true" />
    <MatchText :text="tag.name" :positions="positions" />
    <span class="when">{{ relativeTime(tag.date) }}</span>
  </PickerRow>
</template>

<style scoped>
.lead {
  flex: none;
  width: var(--fold);
  color: var(--text-muted);
}

.when {
  margin-left: auto;
  padding-left: var(--s13);
  font-size: var(--fs-xs);
  color: var(--text-muted);
  white-space: nowrap;
}
</style>
