<script setup lang="ts">
// Box: the stashes, newest first, with a button to stash the current changes.
import { t } from "@/i18n";
import { useRepoStore } from "@/stores/repo";
import StashRow from "../rows/StashRow.vue";
import EmptyNote from "./EmptyNote.vue";
import NewStashButton from "./NewStashButton.vue";
import SectionHeader from "./SectionHeader.vue";

const repo = useRepoStore();
</script>

<template>
  <SectionHeader :title="t('sidebar.sections.stashes')">
    <NewStashButton />
  </SectionHeader>
  <StashRow v-for="s in repo.stashes" :key="s.hash" :stash="s" />
  <EmptyNote v-if="repo.stashes.length === 0">{{ t("sidebar.empty.stashes") }}</EmptyNote>
</template>
