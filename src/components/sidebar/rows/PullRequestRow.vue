<script setup lang="ts">
// Box: one open pull request: number, title and author. Click shows its branch in History when it
// is here, double-click opens it on GitHub, right-click opens its menu.
import { computed } from "vue";
import type { PullRequest } from "@/api";
import { t } from "@/i18n";
import { openPullRequestMenu } from "@/menus";
import { useGithubStore } from "@/stores/github";
import { useHistoryStore } from "@/stores/history";
import { useRepoStore } from "@/stores/repo";
import AvatarImg from "@/components/ui/AvatarImg.vue";
import RowName from "@/components/ui/RowName.vue";
import RowBadge from "./RowBadge.vue";
import SidebarRow from "./SidebarRow.vue";

const props = defineProps<{ pr: PullRequest }>();
const github = useGithubStore();
const history = useHistoryStore();
const repo = useRepoStore();

const title = computed(() =>
  [
    `#${props.pr.number} ${props.pr.title}`,
    t("sidebar.pull.branches", { head: props.pr.head, base: props.pr.base }),
    t("sidebar.pull.by", { author: props.pr.author }),
    t("sidebar.pull.openHint"),
  ].join("\n"),
);

function show() {
  const branches = repo.branchInfo?.branches ?? [];
  const b =
    branches.find((x) => x.kind === "local" && x.branch === props.pr.head) ??
    branches.find((x) => x.kind === "remote" && x.branch === props.pr.head);
  if (b) history.showBranch(b);
}
</script>

<template>
  <SidebarRow
    class="pull"
    flat
    :title="title"
    @click="show"
    @dblclick="github.open(pr.url)"
    @contextmenu.prevent.stop="openPullRequestMenu(pr, $event.clientX, $event.clientY)"
  >
    <AvatarImg :login="pr.author" :size="0.875" />
    <span class="number muted">#{{ pr.number }}</span>
    <RowName>{{ pr.title }}</RowName>
    <RowBadge v-if="pr.draft">{{ t("sidebar.pull.draft") }}</RowBadge>
  </SidebarRow>
</template>

<style scoped>
.number {
  flex: none;
  font-size: var(--fs-xs);
  font-variant-numeric: tabular-nums;
}
</style>
