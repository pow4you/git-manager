<script setup lang="ts">
// Box: a protected branch has commits its upstream does not: offers to move them to branches
// (opens Resplit with the stray commits grouped into branches).
import { ArrowRightLeftIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import DismissButton from "@/components/ui/DismissButton.vue";
import Button from "@/components/ui/Button.vue";

const operations = useOperationsStore();
const repo = useRepoStore();
</script>

<template>
  <div v-if="repo.strayCommits && !operations.message" class="stray-bar flex items-center justify-between gap-13 py-8 px-13 border-b border-border bg-badge-local text-badge-local-text">
    <span>{{
      t(
        "banners.stray",
        { branch: repo.strayCommits.branch, upstream: repo.strayCommits.upstream ?? "" },
        repo.strayCommits.ahead,
      )
    }}</span>
    <span class="flex shrink-0 gap-5">
      <Button variant="primary" :title="t('banners.moveToBranchesTitle')" @click="operations.moveStrayCommits">
        <ArrowRightLeftIcon :size="14" aria-hidden="true" />
        {{ t("banners.moveToBranches") }}
      </Button>
      <DismissButton @click="repo.dismissStray" />
    </span>
  </div>
</template>
