<script setup lang="ts">
// Box: the left column. View tabs on top, the sections (branches, worktrees, stashes, tags...), and
// the footer.
import SidebarFooter from "./SidebarFooter.vue";
import SidebarSections from "./sections/SidebarSections.vue";
import ViewTabs from "./tabs/ViewTabs.vue";
</script>

<template>
  <aside class="sidebar">
    <ViewTabs />
    <SidebarSections class="list" />
    <SidebarFooter />
  </aside>
</template>

<style scoped>
.sidebar {
  display: flex;
  flex-direction: column;
  min-height: 0;
  border-right: 0.0625rem solid var(--border);
}

.list {
  flex: 1;
}
</style>
