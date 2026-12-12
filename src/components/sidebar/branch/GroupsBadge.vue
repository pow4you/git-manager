<script setup lang="ts">
// Element: on a branch whose commits fall into independent changes: opens Resplit.
import type { Branch } from "@/api";
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";

defineProps<{ branch: Branch }>();
const repo = useRepoStore();
const operations = useOperationsStore();
</script>

<template>
  <button
    v-if="repo.groupCounts[branch.branch]"
    class="badge groups"
    :title="t('sidebar.groupsTitle', { n: repo.groupCounts[branch.branch] })"
    @click.stop="operations.resplit(branch.branch)"
  >
    {{ t("sidebar.groups", { n: repo.groupCounts[branch.branch] }) }}
  </button>
</template>

<style scoped>
.groups {
  flex: none;
  cursor: pointer;
  border: 0.0625rem solid var(--border);
  background: var(--bg);
  color: var(--accent);
}

.groups:hover {
  background: var(--bg-hover);
}
</style>
