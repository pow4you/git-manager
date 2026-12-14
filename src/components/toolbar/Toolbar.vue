<script setup lang="ts">
// Box: the bar at the top: which repository and branch, then the actions on them, the account
// and Settings.
import { useReposStore } from "@/stores/repos";
import BranchSwitcher from "./branch/BranchSwitcher.vue";
import AccountButton from "./buttons/AccountButton.vue";
import OpenInIdeButton from "./buttons/OpenInIdeButton.vue";
import PublishButton from "./buttons/PublishButton.vue";
import PullButton from "./buttons/PullButton.vue";
import PushButton from "./buttons/PushButton.vue";
import ReshapeButton from "./buttons/ReshapeButton.vue";
import SettingsButton from "./buttons/SettingsButton.vue";
import SyncButton from "./buttons/SyncButton.vue";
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
      <div class="pill">
        <SyncButton />
        <PullButton />
        <PushButton />
        <PublishButton />
      </div>
      <span class="sep" aria-hidden="true" />
      <UndoButton />
      <ReshapeButton />
      <OpenInIdeButton />
      <span class="sep" aria-hidden="true" />
      <AccountButton />
      <SettingsButton />
    </template>
  </header>
</template>

<style scoped>
/* Every control in here is a ToolbarButton; this only lays them out. */
.toolbar {
  container: toolbar / inline-size;
  display: flex;
  align-items: center;
  gap: var(--s5);
  height: var(--h-bar);
  flex: none;
  padding: 0 var(--s13);
  border-bottom: 0.0625rem solid var(--border);
}

.spacer {
  flex: 1;
}

/* Sync, Pull, Push (and Publish) as one white control split by hairlines: several actions, one
   tool. Push fills its whole segment with the accent when there is something to push. */
.pill {
  display: flex;
  align-items: stretch;
  height: var(--h-tool);
  overflow: hidden;
  border-radius: var(--radius);
  background: var(--toolbar-control);
  box-shadow:
    0 0 0 0.0625rem color-mix(in srgb, var(--text) 6%, transparent),
    0 0.0625rem 0.125rem color-mix(in srgb, var(--text) 12%, transparent);
}

.pill :deep(.tb) {
  height: 100%;
  padding: 0 0.625rem;
  border: none;
  border-radius: 0;
}

.pill :deep(.tb + .tb) {
  box-shadow: inset 0.0625rem 0 0 color-mix(in srgb, var(--text) 10%, transparent);
}

.pill :deep(.tb.primary) {
  box-shadow: none;
}

.pill :deep(.tb:not(.primary, .pressed)) {
  background: transparent;
}

.pill :deep(.tb:not(.primary, .pressed):hover:not(:disabled)) {
  background: color-mix(in srgb, var(--text) 6%, transparent);
}

/* Groups: repository and branch | staying in sync | working on the branch | who and Settings. */
.sep {
  flex: none;
  width: 0.0625rem;
  height: var(--s21);
  margin: 0 var(--s3);
  background: var(--border);
}
</style>
