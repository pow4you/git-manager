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
      <FetchButton />
      <PullButton />
      <PushButton />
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
  gap: 0.5rem;
  padding: 0.375rem 0.625rem;
  border-bottom: 0.0625rem solid var(--border);
}

.spacer {
  flex: 1;
}
</style>
