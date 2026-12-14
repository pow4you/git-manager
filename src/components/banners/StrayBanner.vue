<script setup lang="ts">
// Box: a protected branch has commits its upstream does not: offers to move them to branches.
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import DismissButton from "@/components/ui/DismissButton.vue";
import MoveToBranchesButton from "./MoveToBranchesButton.vue";

const operations = useOperationsStore();
const repo = useRepoStore();
</script>

<template>
  <div v-if="repo.strayCommits && !operations.message" class="stray-bar">
    <span>{{
      t(
        "banners.stray",
        { branch: repo.strayCommits.branch, upstream: repo.strayCommits.upstream ?? "" },
        repo.strayCommits.ahead,
      )
    }}</span>
    <span class="actions">
      <MoveToBranchesButton />
      <DismissButton @click="repo.dismissStray" />
    </span>
  </div>
</template>

<style scoped>
.stray-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--s13);
  padding: var(--s8) var(--s13);
  background: var(--badge-local);
  color: var(--badge-local-text);
  border-bottom: 0.0625rem solid var(--border);
}

.actions {
  display: flex;
  gap: var(--s5);
  flex: none;
}
</style>
