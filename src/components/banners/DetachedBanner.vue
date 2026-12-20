<script setup lang="ts">
// Box: on a detached HEAD with commits no branch has: says they are kept, and offers a branch
// for them.
import { GitBranchPlusIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useOperationsStore } from "@/stores/operations";
import Button from "@/components/ui/Button.vue";
import { useBranchesVM } from "@/viewmodels/branches";

const dialogs = useDialogsStore();
const operations = useOperationsStore();
const branches = useBranchesVM();
</script>

<template>
  <div
    v-if="branches.branchInfo?.detachedWork && branches.branchInfo.headHash && !operations.message"
    class="flex items-center justify-between gap-13 py-8 px-13 border-b border-border bg-badge-local text-badge-local-text"
  >
    <span>{{ t("banners.detached", branches.branchInfo.detachedWork) }}</span>
    <Button variant="primary" @click="dialogs.open('branch', { mode: 'create', start: branches.branchInfo.headHash })">
      <GitBranchPlusIcon :size="14" aria-hidden="true" />
      {{ t("banners.detachedBranch") }}
    </Button>
  </div>
</template>
