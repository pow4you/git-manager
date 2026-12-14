<script setup lang="ts">
// Box: "This clone", shown only for a clone that holds less than the whole repository: what it
// lacks, one line each, with the button that fetches the rest.
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useThisCloneStore } from "@/stores/thisClone";
import SectionHeader from "../list/SectionHeader.vue";
import ThisCloneLine from "./ThisCloneLine.vue";

const clone = useThisCloneStore();
const dialogs = useDialogsStore();
</script>

<template>
  <section v-if="clone.partial && clone.state" class="this-clone">
    <SectionHeader :title="t('sidebar.thisClone.title')" />
    <ThisCloneLine
      v-if="clone.state.shallowSince"
      :text="t('sidebar.thisClone.history', { date: clone.state.shallowSince })"
      :action="t('sidebar.thisClone.fetchMore')"
      @run="dialogs.open('completeClone', { action: 'history' })"
    />
    <ThisCloneLine
      v-if="clone.state.filter"
      :text="t('sidebar.thisClone.files')"
      :action="t('sidebar.thisClone.downloadAll')"
      @run="dialogs.open('completeClone', { action: 'files' })"
    />
    <ThisCloneLine
      v-if="clone.state.folders"
      :text="clone.state.folders.length ? t('sidebar.thisClone.folders', clone.state.folders.length) : t('sidebar.thisClone.topOnly')"
      :title="clone.state.folders.join(', ')"
      :action="t('sidebar.thisClone.changeFolders')"
      @run="dialogs.open('completeClone', { action: 'folders' })"
    />
    <ThisCloneLine
      v-if="clone.state.singleBranch"
      :text="t('sidebar.thisClone.branch', { branch: clone.state.singleBranch })"
      :action="t('sidebar.thisClone.fetchBranches')"
      @run="dialogs.open('completeClone', { action: 'branches' })"
    />
  </section>
</template>

<style scoped>
.this-clone {
  border-top: 0.0625rem solid var(--border);
  padding-bottom: var(--s5);
}
</style>
