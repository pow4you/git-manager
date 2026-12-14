<script setup lang="ts">
// Box: the Local section: local branches, grouped by role under a branch layout.
import { computed } from "vue";
import { t } from "@/i18n";
import { useSidebarStore } from "@/stores/sidebar";
import EmptyNote from "../list/EmptyNote.vue";
import LocalSection from "../list/LocalSection.vue";
import NewBranchButton from "../list/NewBranchButton.vue";
import SortButton from "../list/SortButton.vue";
import SidebarSection from "./SidebarSection.vue";

const sidebar = useSidebarStore();
const titled = computed(() => sidebar.localSections.length > 1 || sidebar.localSections[0]?.role !== null);
</script>

<template>
  <SidebarSection id="local" :title="t('sidebar.sections.local')" :count="sidebar.local.length">
    <template #actions>
      <SortButton />
      <NewBranchButton />
    </template>
    <LocalSection v-for="sec in sidebar.localSections" :key="sec.role ?? 'local'" :section="sec" :titled="titled" />
    <EmptyNote v-if="sidebar.filtering && sidebar.local.length === 0">{{ t("sidebar.empty.noMatches") }}</EmptyNote>
  </SidebarSection>
</template>
