<script setup lang="ts">
// Element: brings the upstream branch into the checked-out one; shows how many commits are behind.
// Hidden while the repository has no GitHub remote yet (Publish is shown instead).
import { ArrowDownToLineIcon } from "@lucide/vue";
import ToolbarButton from "../ToolbarButton.vue";
import { computed } from "vue";
import { t } from "@/i18n";
import { useForgeVM } from "@/viewmodels/forge";
import { useOperationsStore } from "@/stores/operations";
import ToolbarCount from "./ToolbarCount.vue";
import { useBranchesVM } from "@/viewmodels/branches";
import { useRewriteVM } from "@/viewmodels/rewrite";
import { useSyncVM } from "@/viewmodels/sync";

const forge = useForgeVM();
const operations = useOperationsStore();
const sync = useSyncVM();
const rewrite = useRewriteVM();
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
    :disabled="operations.busy || rewrite.opBlocked || !branches.headBranch.upstream"
    :label="t('toolbar.pull')"
    collapse="late"
    :title="title"
    @click="sync.pull"
  >
    <template #trail><ToolbarCount v-if="branches.headBranch.behind">&darr;{{ branches.headBranch.behind }}</ToolbarCount></template>
  </ToolbarButton>
</template>
