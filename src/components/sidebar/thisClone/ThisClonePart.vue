<script setup lang="ts">
// Box: "This clone", shown only for a clone that holds less than the whole repository: what it
// lacks, one line each, with the button that fetches the rest.
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import SectionHeader from "../list/SectionHeader.vue";
import ThisCloneLine from "./ThisCloneLine.vue";

const repos = useRepositoriesVM();
const dialogs = useDialogsStore();
</script>

<template>
  <section v-if="repos.partial && repos.cloneState" class="border-t border-border pb-5">
    <SectionHeader :title="t('sidebar.thisClone.title')" />
    <ThisCloneLine
      v-if="repos.cloneState.shallowSince"
      :text="t('sidebar.thisClone.history', { date: repos.cloneState.shallowSince })"
      :action="t('sidebar.thisClone.fetchMore')"
      @run="dialogs.open('completeClone', { action: 'history' })"
    />
    <ThisCloneLine
      v-if="repos.cloneState.filter"
      :text="t('sidebar.thisClone.files')"
      :action="t('sidebar.thisClone.downloadAll')"
      @run="dialogs.open('completeClone', { action: 'files' })"
    />
    <ThisCloneLine
      v-if="repos.cloneState.folders"
      :text="repos.cloneState.folders.length ? t('sidebar.thisClone.folders', repos.cloneState.folders.length) : t('sidebar.thisClone.topOnly')"
      :title="repos.cloneState.folders.join(', ')"
      :action="t('sidebar.thisClone.changeFolders')"
      @run="dialogs.open('completeClone', { action: 'folders' })"
    />
    <ThisCloneLine
      v-if="repos.cloneState.singleBranch"
      :text="t('sidebar.thisClone.branch', { branch: repos.cloneState.singleBranch })"
      :action="t('sidebar.thisClone.fetchBranches')"
      @run="dialogs.open('completeClone', { action: 'branches' })"
    />
  </section>
</template>
