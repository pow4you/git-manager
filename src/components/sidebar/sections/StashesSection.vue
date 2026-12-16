<script setup lang="ts">
// Box: the Stashes section: the stashes, newest first, with a button to stash the current changes.
import { computed } from "vue";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useRepoStore } from "@/stores/repo";
import { filterList } from "@/stores/sidebar";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import StashRow from "../rows/StashRow.vue";
import SidebarSection from "./SidebarSection.vue";
import EmptyNote from "../list/EmptyNote.vue";
import AddButton from "@/components/ui/AddButton.vue";

const repo = useRepoStore();
const dialogs = useDialogsStore();
const sections = useSidebarSectionsStore();
const shown = computed(() => filterList(sections.filter, repo.stashes, (s) => `${s.message} ${s.branch ?? ""}`));
</script>

<template>
  <SidebarSection id="stashes" :title="t('sidebar.sections.stashes')" :count="shown.length">
    <template #actions>
      <AddButton
        :disabled="!repo.files.length"
        :title="repo.files.length ? t('sidebar.newStash') : t('sidebar.noChangesToStash')"
        :label="t('sidebar.newStashLabel')"
        @click="dialogs.open('stash')"
      />
    </template>
    <StashRow v-for="s in shown" :key="s.hash" :stash="s" />
    <EmptyNote v-if="shown.length === 0">
      {{ sections.filter.trim() ? t("sidebar.empty.noMatches") : t("sidebar.empty.stashes") }}
    </EmptyNote>
  </SidebarSection>
</template>
