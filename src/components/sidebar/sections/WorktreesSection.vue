<script setup lang="ts">
// Box: the Worktrees section: every checked-out folder of this repository, this one marked.
import { BrushCleaningIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useWorktreesVM } from "@/viewmodels/worktrees";
import EmptyNote from "../list/EmptyNote.vue";
import WorktreeRow from "../rows/WorktreeRow.vue";
import SidebarSection from "./SidebarSection.vue";
import AddButton from "@/components/ui/AddButton.vue";
import Button from "@/components/ui/Button.vue";

const worktrees = useWorktreesVM();
</script>

<template>
  <SidebarSection id="worktrees" :title="t('sidebar.sections.worktrees')" :count="worktrees.shown.length">
    <template #actions>
      <Button v-if="worktrees.missing" variant="quiet" class="shrink-0 py-0 px-5 text-10 leading-pill" :title="t('sidebar.pruneTitle')" @click="worktrees.prune()">
        <BrushCleaningIcon :size="14" aria-hidden="true" />
        {{ t("sidebar.prune", { n: worktrees.missing }, worktrees.missing) }}
      </Button>
      <AddButton :disabled="!worktrees.start" :title="t('sidebar.newWorktree')" :label="t('sidebar.newWorktreeLabel')" @click="worktrees.start && worktrees.create(worktrees.start)" />
    </template>
    <WorktreeRow v-for="w in worktrees.shown" :key="w.path" :worktree="w" />
    <EmptyNote v-if="worktrees.filtering && worktrees.shown.length === 0">{{ t("sidebar.empty.noMatches") }}</EmptyNote>
    <EmptyNote v-else-if="worktrees.onlyMain">{{ t("sidebar.empty.worktrees") }}</EmptyNote>
  </SidebarSection>
</template>
