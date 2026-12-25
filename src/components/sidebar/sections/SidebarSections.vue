<script setup lang="ts">
// Box: the filter and the stack of sections (Local, Remote, Pull requests, Pipelines,
// Worktrees, Stashes, Tags, Releases, Archive), each folding, scrolling and sized on its own. Hidden
// sections are left out. It measures its height: what nobody chose to open or fold follows the room
// there is. When even a few rows of each open section do not fit, all of it scrolls.
import type { Component } from "vue";
import { onBeforeUnmount, onMounted, ref } from "vue";
import type { SectionId } from "@/stores/sidebarSections";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import ArchiveSection from "./ArchiveSection.vue";
import LocalBranchesSection from "./LocalBranchesSection.vue";
import PipelinesSection from "./PipelinesSection.vue";
import PullRequestsSection from "./PullRequestsSection.vue";
import ReleasesSection from "./ReleasesSection.vue";
import RemoteBranchesSection from "./RemoteBranchesSection.vue";
import SidebarFilter from "./SidebarFilter.vue";
import StashesSection from "./StashesSection.vue";
import TagsSection from "./TagsSection.vue";
import WorktreesSection from "./WorktreesSection.vue";

const sections = useSidebarSectionsStore();
const stack = ref<HTMLElement | null>(null);

// The first header is watched too: a row grows with the text size, which leaves the height as it is.
const observer = new ResizeObserver(() => {
  const el = stack.value;
  if (!el) return;
  const below = parseFloat(getComputedStyle(el).paddingBottom) || 0;
  sections.measure(el.clientHeight - below, el.querySelector<HTMLElement>(".section-bar")?.offsetHeight ?? 0);
});
onMounted(() => {
  if (!stack.value) return;
  observer.observe(stack.value);
  const bar = stack.value.querySelector(".section-bar");
  if (bar) observer.observe(bar);
});
onBeforeUnmount(() => observer.disconnect());

const PARTS: Record<SectionId, Component> = {
  local: LocalBranchesSection,
  remote: RemoteBranchesSection,
  worktrees: WorktreesSection,
  stashes: StashesSection,
  pulls: PullRequestsSection,
  pipelines: PipelinesSection,
  tags: TagsSection,
  releases: ReleasesSection,
  archive: ArchiveSection,
};
</script>

<template>
  <div class="flex flex-col min-h-0">
    <SidebarFilter />
    <div ref="stack" class="flex flex-1 flex-col min-h-0 overflow-x-hidden overflow-y-auto pb-5">
      <component :is="PARTS[id]" v-for="id in sections.visible" :key="id" />
    </div>
  </div>
</template>
