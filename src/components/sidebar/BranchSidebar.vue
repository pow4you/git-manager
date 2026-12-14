<script setup lang="ts">
// Box: the left column. View tabs on top, the branch list, what this clone lacks (if anything),
// and the footer.
import BranchList from "./list/BranchList.vue";
import SidebarFooter from "./SidebarFooter.vue";
import ThisClonePart from "./thisClone/ThisClonePart.vue";
import ViewTabs from "./tabs/ViewTabs.vue";
</script>

<template>
  <aside class="sidebar">
    <ViewTabs />
    <BranchList class="list" />
    <ThisClonePart />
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
