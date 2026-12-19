<script setup lang="ts">
// Box: the Worktrees section: every checked-out folder of this repository, this one marked.
import { BrushCleaningIcon } from "@lucide/vue";
import { computed } from "vue";
import { t } from "@/i18n";
import { useRepoStore } from "@/stores/repo";
import { filterList } from "@/stores/sidebar";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import { useWorktreesStore } from "@/stores/worktrees";
import EmptyNote from "../list/EmptyNote.vue";
import WorktreeRow from "../rows/WorktreeRow.vue";
import SidebarSection from "./SidebarSection.vue";
import AddButton from "@/components/ui/AddButton.vue";
import Button from "@/components/ui/Button.vue";

const worktrees = useWorktreesStore();
const sections = useSidebarSectionsStore();
const repo = useRepoStore();
/** Worktrees whose folder is gone; a button in the header forgets them. */
const missing = computed(() => worktrees.list.filter((w) => w.missing).length);
/** A new worktree starts from the checked-out branch (or commit). */
const start = computed(() => repo.branchInfo?.head ?? repo.branchInfo?.headHash ?? null);
const shown = computed(() => filterList(sections.filter, worktrees.list, (w) => `${w.name} ${w.branch ?? ""}`));
</script>

<template>
  <SidebarSection id="worktrees" :title="t('sidebar.sections.worktrees')" :count="shown.length">
    <template #actions>
      <Button v-if="missing" variant="quiet" class="shrink-0 py-0 px-5 text-10 leading-pill" :title="t('sidebar.pruneTitle')" @click="worktrees.prune()">
        <BrushCleaningIcon :size="14" aria-hidden="true" />
        {{ t("sidebar.prune", { n: missing }, missing) }}
      </Button>
      <AddButton :disabled="!start" :title="t('sidebar.newWorktree')" :label="t('sidebar.newWorktreeLabel')" @click="start && worktrees.create(start)" />
    </template>
    <WorktreeRow v-for="w in shown" :key="w.path" :worktree="w" />
    <EmptyNote v-if="sections.filter.trim() && shown.length === 0">{{ t("sidebar.empty.noMatches") }}</EmptyNote>
    <EmptyNote v-else-if="worktrees.onlyMain">{{ t("sidebar.empty.worktrees") }}</EmptyNote>
  </SidebarSection>
</template>
