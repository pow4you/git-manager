<script setup lang="ts">
// Box: the Worktrees section: every checked-out folder of this repository, this one marked.
import { computed } from "vue";
import { t } from "@/i18n";
import { filterList } from "@/stores/sidebar";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import { useWorktreesStore } from "@/stores/worktrees";
import EmptyNote from "../list/EmptyNote.vue";
import NewWorktreeButton from "../list/NewWorktreeButton.vue";
import PruneWorktreesButton from "../list/PruneWorktreesButton.vue";
import WorktreeRow from "../rows/WorktreeRow.vue";
import SidebarSection from "./SidebarSection.vue";

const worktrees = useWorktreesStore();
const sections = useSidebarSectionsStore();
const shown = computed(() => filterList(sections.filter, worktrees.list, (w) => `${w.name} ${w.branch ?? ""}`));
</script>

<template>
  <SidebarSection id="worktrees" :title="t('sidebar.sections.worktrees')" :count="shown.length">
    <template #actions>
      <PruneWorktreesButton />
      <NewWorktreeButton />
    </template>
    <WorktreeRow v-for="w in shown" :key="w.path" :worktree="w" />
    <EmptyNote v-if="sections.filter.trim() && shown.length === 0">{{ t("sidebar.empty.noMatches") }}</EmptyNote>
    <EmptyNote v-else-if="worktrees.onlyMain">{{ t("sidebar.empty.worktrees") }}</EmptyNote>
  </SidebarSection>
</template>
