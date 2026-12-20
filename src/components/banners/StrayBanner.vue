<script setup lang="ts">
// Box: a protected branch has commits its upstream does not: offers to move them to branches
// (opens Resplit with the stray commits grouped into branches).
import { ArrowRightLeftIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import DismissButton from "@/components/ui/DismissButton.vue";
import Button from "@/components/ui/Button.vue";
import { useBranchesVM } from "@/viewmodels/branches";

const operations = useOperationsStore();
const branches = useBranchesVM();
</script>

<template>
  <div v-if="branches.strayCommits && !operations.message" class="stray-bar flex items-center justify-between gap-13 py-8 px-13 border-b border-border bg-badge-local text-badge-local-text">
    <span>{{
      t(
        "banners.stray",
        { branch: branches.strayCommits.branch, upstream: branches.strayCommits.upstream ?? "" },
        branches.strayCommits.ahead,
      )
    }}</span>
    <span class="flex shrink-0 gap-5">
      <Button variant="primary" :title="t('banners.moveToBranchesTitle')" @click="operations.moveStrayCommits">
        <ArrowRightLeftIcon :size="14" aria-hidden="true" />
        {{ t("banners.moveToBranches") }}
      </Button>
      <DismissButton @click="branches.dismissStray" />
    </span>
  </div>
</template>
