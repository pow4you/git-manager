<script setup lang="ts">
// Element: brings the upstream branch into the checked-out one; shows how many commits are behind.
// Hidden while the repository has no GitHub remote yet (Publish is shown instead).
import { ArrowDownToLineIcon } from "lucide-vue-next";
import ToolbarButton from "../ToolbarButton.vue";
import { computed } from "vue";
import { t } from "@/i18n";
import { useGithubStore } from "@/stores/github";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import ToolbarCount from "./ToolbarCount.vue";

const github = useGithubStore();
const operations = useOperationsStore();
const repo = useRepoStore();

const title = computed(() => {
  const b = repo.headBranch;
  if (!b) return "";
  return b.upstream
    ? t("toolbar.pullTitle", { upstream: b.upstream, branch: b.branch })
    : t("toolbar.pullNoUpstream", { branch: b.branch });
});
</script>

<template>
  <ToolbarButton
    v-if="repo.headBranch && !github.canPublish"
    :icon="ArrowDownToLineIcon"
    :disabled="operations.busy || repo.opBlocked || !repo.headBranch.upstream"
    :label="t('toolbar.pull')"
    collapse="late"
    :title="title"
    @click="operations.pull"
  >
    <template #trail><ToolbarCount v-if="repo.headBranch.behind">&darr;{{ repo.headBranch.behind }}</ToolbarCount></template>
  </ToolbarButton>
</template>
