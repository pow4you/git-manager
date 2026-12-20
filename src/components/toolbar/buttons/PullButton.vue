<script setup lang="ts">
// Element: brings the upstream branch into the checked-out one; shows how many commits are behind.
// Hidden while the repository has no GitHub remote yet (Publish is shown instead).
import { ArrowDownToLineIcon } from "@lucide/vue";
import ToolbarButton from "../ToolbarButton.vue";
import { computed } from "vue";
import { t } from "@/i18n";
import { useForgeVM } from "@/viewmodels/forge";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import ToolbarCount from "./ToolbarCount.vue";
import { useBranchesVM } from "@/viewmodels/branches";

const forge = useForgeVM();
const operations = useOperationsStore();
const repo = useRepoStore();
const branches = useBranchesVM();

const title = computed(() => {
  const b = branches.headBranch;
  if (!b) return "";
  return b.upstream
    ? t("toolbar.pullTitle", { upstream: b.upstream, branch: b.branch })
    : t("toolbar.pullNoUpstream", { branch: b.branch });
});
</script>

<template>
  <ToolbarButton
    v-if="branches.headBranch && !forge.canPublish"
    :icon="ArrowDownToLineIcon"
    :disabled="operations.busy || repo.opBlocked || !branches.headBranch.upstream"
    :label="t('toolbar.pull')"
    collapse="late"
    :title="title"
    @click="operations.pull"
  >
    <template #trail><ToolbarCount v-if="branches.headBranch.behind">&darr;{{ branches.headBranch.behind }}</ToolbarCount></template>
  </ToolbarButton>
</template>
