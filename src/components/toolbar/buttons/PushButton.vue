<script setup lang="ts">
// Element: pushes the checked-out branch; shows how many commits are ahead, or "new".
import { ArrowUpFromLineIcon } from "lucide-vue-next";
import { t } from "@/i18n";
import { useGithubStore } from "@/stores/github";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import ToolbarCount from "./ToolbarCount.vue";

const github = useGithubStore();
const operations = useOperationsStore();
const repo = useRepoStore();
</script>

<template>
  <button
    v-if="repo.headBranch && github.canPush"
    :class="{ primary: repo.headBranch.ahead > 0 }"
    :disabled="operations.busy || repo.opBlocked"
    :title="t('toolbar.pushTitle', { remote: github.pushRemote ?? '', branch: repo.headBranch.branch })"
    @click="operations.push(repo.headBranch.branch)"
  >
    <ArrowUpFromLineIcon class="ico" :size="15" :stroke-width="1.75" aria-hidden="true" />
    {{ t("toolbar.push") }}<ToolbarCount v-if="repo.headBranch.ahead">&uarr;{{ repo.headBranch.ahead }}</ToolbarCount
    ><ToolbarCount v-else-if="!repo.headBranch.upstream">{{ t("toolbar.pushNew") }}</ToolbarCount>
  </button>
</template>
