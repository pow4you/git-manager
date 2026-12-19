<script setup lang="ts">
// Box: the left column. View tabs on top, the sections (branches, worktrees, stashes, tags...),
// what this clone lacks (if anything), and the footer.
import SidebarFooter from "./SidebarFooter.vue";
import SidebarSections from "./sections/SidebarSections.vue";
import ThisClonePart from "./thisClone/ThisClonePart.vue";
import ViewTabs from "./tabs/ViewTabs.vue";
</script>

<template>
  <aside data-surface="sidebar" class="flex flex-col min-h-0 border-r border-border">
    <ViewTabs />
    <SidebarSections class="flex-1" />
    <ThisClonePart />
    <SidebarFooter />
  </aside>
</template>
