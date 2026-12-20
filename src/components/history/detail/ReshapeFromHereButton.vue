<script setup lang="ts">
// Element: opens Reshape with this commit as the first one to change.
import { ShuffleIcon } from "@lucide/vue";
import { computed } from "vue";
import type { CommitDetail } from "@/api";
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import Button from "@/components/ui/Button.vue";
import { useBranchesVM } from "@/viewmodels/branches";
import { useRewriteVM } from "@/viewmodels/rewrite";

const props = defineProps<{ commit: CommitDetail }>();
const rewrite = useRewriteVM();
const branches = useBranchesVM();
const operations = useOperationsStore();

const disabled = computed(
  () => !branches.branchInfo?.head || rewrite.op?.kind !== "none" || props.commit.parents.length === 0,
);
</script>

<template>
  <Button :disabled="disabled" :title="t('history.detail.reshapeTitle')" @click="operations.reshape(`${commit.hash}^`)">
    <ShuffleIcon :size="14" aria-hidden="true" />
    {{ t("history.detail.reshapeFromHere") }}
  </Button>
</template>
