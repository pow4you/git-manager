<script setup lang="ts">
// Box: the filter and the stack of sections (Local, Remote, Worktrees, Stashes, Pull requests,
// Tags), each folding, scrolling and sized on its own. Hidden sections are left out.
import type { Component } from "vue";
import type { SectionId } from "@/stores/sidebarSections";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import LocalBranchesSection from "./LocalBranchesSection.vue";
import PullRequestsSection from "./PullRequestsSection.vue";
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
  tags: TagsSection,
};
</script>

<template>
  <div class="sidebar-sections">
    <SidebarFilter />
    <div class="stack">
      <component :is="PARTS[id]" v-for="id in sections.visible" :key="id" />
    </div>
  </div>
</template>

<style scoped>
.sidebar-sections {
  display: flex;
  flex-direction: column;
  min-height: 0;
}

.stack {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  padding-bottom: var(--s5);
}
</style>
