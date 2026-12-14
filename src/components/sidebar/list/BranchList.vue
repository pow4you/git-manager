<script setup lang="ts">
// Box: the scrolling list of local branch sections, one section per remote, and the stashes.
import { useSidebarStore } from "@/stores/sidebar";
import LocalSection from "./LocalSection.vue";
import RemoteSection from "./RemoteSection.vue";
import StashSection from "./StashSection.vue";

const sidebar = useSidebarStore();
</script>

<template>
  <div class="scroll">
    <LocalSection v-for="(sec, i) in sidebar.localSections" :key="sec.role ?? 'local'" :section="sec" :first="i === 0" />
    <RemoteSection v-for="sec in sidebar.remoteSections" :key="sec.remote" :section="sec" />
    <StashSection />
  </div>
</template>

<style scoped>
.scroll {
  overflow: auto;
  padding: var(--s8) 0;
}
</style>
