<script setup lang="ts">
// Element: on a period branch whose period is over: merges it into integration, starts the next.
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
    v-if="repo.roles?.ended.includes(branch.branch)"
    class="mini row-action"
    :title="
      t('sidebar.closeTitle', {
        branch: branch.branch,
        integration: repo.roles.integration ?? '',
        next: repo.roles.currentPeriod ?? '',
      })
    "
    @click.stop="operations.closePeriod(branch.branch)"
  >
    {{ t("sidebar.close") }}
  </button>
</template>

<style scoped>
.row-action {
  flex: none;
  padding: 0 var(--s5);
  font-size: var(--fs-xs);
  line-height: 1rem;
  font-weight: 500;
}
</style>
