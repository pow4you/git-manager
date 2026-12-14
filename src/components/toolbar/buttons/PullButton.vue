<script setup lang="ts">
// Element: brings the upstream branch into the checked-out one; shows how many commits are behind.
// Hidden while the repository has no GitHub remote yet (Publish is shown instead).
import { ArrowDownToLineIcon } from "lucide-vue-next";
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
  <button
    v-if="repo.headBranch && !github.canPublish"
    :disabled="operations.busy || repo.opBlocked || !repo.headBranch.upstream"
    :title="title"
    @click="operations.pull"
  >
    <ArrowDownToLineIcon class="ico" :size="15" :stroke-width="1.75" aria-hidden="true" />
    {{ t("toolbar.pull") }}<ToolbarCount v-if="repo.headBranch.behind">&darr;{{ repo.headBranch.behind }}</ToolbarCount>
  </button>
</template>
