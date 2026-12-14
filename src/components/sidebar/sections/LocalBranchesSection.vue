<script setup lang="ts">
// Box: the Local section: local branches, grouped by role under a branch layout. A branch dropped
// on the section outside a folder or branch row moves out of its folder to the top level.
import { computed } from "vue";
import type { DropDetail } from "@/drag";
import { t } from "@/i18n";
import { dropIntoFolder } from "@/menus";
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
  <SidebarSection
    id="local"
    :title="t('sidebar.sections.local')"
    :count="sidebar.local.length"
    data-accept="branch"
    :data-hint-branch="t('sidebar.dropToTop')"
    @gm-drop="dropIntoFolder(($event as CustomEvent<DropDetail>).detail, '')"
  >
    <template #actions>
      <SortButton />
      <NewBranchButton />
    </template>
    <LocalSection v-for="sec in sidebar.localSections" :key="sec.role ?? 'local'" :section="sec" :titled="titled" />
    <EmptyNote v-if="sidebar.filtering && sidebar.local.length === 0">{{ t("sidebar.empty.noMatches") }}</EmptyNote>
  </SidebarSection>
</template>
