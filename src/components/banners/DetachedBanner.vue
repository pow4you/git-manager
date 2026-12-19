<script setup lang="ts">
// Box: on a detached HEAD with commits no branch has: says they are kept, and offers a branch
// for them.
import { GitBranchPlusIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import Button from "@/components/ui/Button.vue";

const dialogs = useDialogsStore();
const operations = useOperationsStore();
const repo = useRepoStore();
</script>

<template>
  <div
    v-if="repo.branchInfo?.detachedWork && repo.branchInfo.headHash && !operations.message"
    class="flex items-center justify-between gap-13 py-8 px-13 border-b border-border bg-badge-local text-badge-local-text"
  >
    <span>{{ t("banners.detached", repo.branchInfo.detachedWork) }}</span>
    <Button variant="primary" @click="dialogs.open('branch', { mode: 'create', start: repo.branchInfo.headHash })">
      <GitBranchPlusIcon :size="14" aria-hidden="true" />
      {{ t("banners.detachedBranch") }}
    </Button>
  </div>
</template>
