<script setup lang="ts">
// Box: the filter and the stack of sections (Local, Remote, Worktrees, Stashes, Pull requests,
// Pipelines, Tags, Releases, Archive), each folding, scrolling and sized on its own. Hidden sections are left out.
import type { Component } from "vue";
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
    <div class="flex flex-1 flex-col min-h-0 overflow-hidden pb-5">
      <component :is="PARTS[id]" v-for="id in sections.visible" :key="id" />
    </div>
  </div>
</template>
