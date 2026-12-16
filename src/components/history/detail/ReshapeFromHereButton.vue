<script setup lang="ts">
// Element: opens Reshape with this commit as the first one to change.
import { computed } from "vue";
import type { CommitDetail } from "@/api";
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import Button from "@/components/ui/Button.vue";

const props = defineProps<{ commit: CommitDetail }>();
const repo = useRepoStore();
const operations = useOperationsStore();

const disabled = computed(
  () => !repo.branchInfo?.head || repo.op?.kind !== "none" || props.commit.parents.length === 0,
);
</script>

<template>
  <Button :disabled="disabled" :title="t('history.detail.reshapeTitle')" @click="operations.reshape(`${commit.hash}^`)">
    {{ t("history.detail.reshapeFromHere") }}
  </Button>
</template>
