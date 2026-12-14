<script setup lang="ts">
// Box: the bar at the top: which repository and branch, then the actions on them, the account
// and Settings.
import { useReposStore } from "@/stores/repos";
import BranchSwitcher from "./branch/BranchSwitcher.vue";
import AccountButton from "./buttons/AccountButton.vue";
import FetchButton from "./buttons/FetchButton.vue";
import OpenInIdeButton from "./buttons/OpenInIdeButton.vue";
import PublishButton from "./buttons/PublishButton.vue";
import PullButton from "./buttons/PullButton.vue";
import PushButton from "./buttons/PushButton.vue";
import RefreshButton from "./buttons/RefreshButton.vue";
import ReshapeButton from "./buttons/ReshapeButton.vue";
import SettingsButton from "./buttons/SettingsButton.vue";
import UndoButton from "./buttons/UndoButton.vue";
import RepoSwitcher from "./repo/RepoSwitcher.vue";

const repos = useReposStore();
</script>

<template>
  <header class="toolbar">
    <RepoSwitcher />
    <BranchSwitcher v-if="repos.current" />
    <div class="spacer" />
    <template v-if="repos.current">
      <div class="sync">
        <FetchButton />
        <PullButton />
        <PushButton />
      </div>
      <PublishButton />
      <UndoButton />
      <ReshapeButton />
      <RefreshButton />
      <OpenInIdeButton />
      <AccountButton />
      <SettingsButton />
    </template>
  </header>
</template>

<style scoped>
.toolbar {
  display: flex;
  align-items: center;
  gap: var(--s8);
  height: var(--h-bar);
  flex: none;
  padding: 0 var(--s13);
  border-bottom: 0.0625rem solid var(--border);
}

.toolbar > :deep(button),
.toolbar :deep(.sync > button) {
  min-height: var(--h-control);
}

/* Fetch, Pull and Push read as one control: they are the three steps of staying in sync. */
.sync {
  display: flex;
}

.sync > :deep(button) {
  height: var(--h-control);
  border-radius: 0;
}

.sync > :deep(button:not(:first-child)) {
  margin-left: -0.0625rem;
}

.sync > :deep(button:first-child) {
  border-radius: var(--radius-lg) 0 0 var(--radius-lg);
}

.sync > :deep(button:last-child) {
  border-radius: 0 var(--radius-lg) var(--radius-lg) 0;
}

.sync > :deep(button:only-child) {
  border-radius: var(--radius-lg);
}

.spacer {
  flex: 1;
}
</style>
