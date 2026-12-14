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

/* Toolbar buttons are quiet: no fill or edge until hovered, an icon before the label. */
.toolbar > :deep(button),
.sync > :deep(button) {
  display: inline-flex;
  align-items: center;
  gap: var(--s5);
  height: var(--h-tool);
  padding: 0 var(--s8);
  background: transparent;
  border-color: transparent;
  box-shadow: none;
}

.toolbar > :deep(button:hover:not(:disabled)),
.sync > :deep(button:hover:not(:disabled)) {
  background: color-mix(in srgb, var(--text) 9%, transparent);
  border-color: transparent;
}

.toolbar > :deep(button.icon) {
  width: var(--h-tool);
  padding: 0;
}

.toolbar :deep(.ico) {
  flex: none;
}

/* Fetch, Pull and Push read as one control: they are the three steps of staying in sync. */
.sync {
  display: flex;
  gap: var(--s2);
  padding: var(--s2);
  border: 0.0625rem solid color-mix(in srgb, var(--text) 18%, transparent);
  border-radius: calc(var(--radius) + var(--s2));
  background: var(--bg);
  box-shadow: var(--btn-shadow);
}

.sync > :deep(button) {
  height: calc(var(--h-tool) - 2 * var(--s2) - 0.125rem);
}

.sync > :deep(button.primary),
.sync > :deep(button.primary:hover:not(:disabled)) {
  background: var(--accent);
  color: var(--accent-contrast);
}
</style>
