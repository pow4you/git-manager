<script setup lang="ts">
// Box: one open pull or merge request: author, number, title, and marks for a fork, a draft, the
// review and the checks. Click shows its head in History (fetching it when it is not here),
// double-click opens it on the forge, right-click opens its menu.
import { computed } from "vue";
import type { PullRequest } from "@/api";
import { t } from "@/i18n";
import { openPullRequestMenu } from "@/menus";
import { forkBranch, useForgeWorkStore } from "@/stores/forgeWork";
import { useGithubStore } from "@/stores/github";
import AvatarImg from "@/components/ui/AvatarImg.vue";
import RowName from "@/components/ui/RowName.vue";
import ChecksSummaryDot from "../branch/ChecksSummaryDot.vue";
import ReviewBadge from "./ReviewBadge.vue";
import RowBadge from "./RowBadge.vue";
import SidebarRow from "./SidebarRow.vue";

const props = defineProps<{ pr: PullRequest }>();
const github = useGithubStore();
const work = useForgeWorkStore();

const checks = computed(() => work.checksOf(props.pr));
const title = computed(() =>
  [
    `${github.words.sign}${props.pr.number} ${props.pr.title}`,
    t("sidebar.pull.branches", { head: props.pr.head, base: props.pr.base }),
    t("sidebar.pull.by", { author: props.pr.author }),
    t("forge.showHint", { ...github.words }),
  ].join("\n"),
);
</script>

<template>
  <SidebarRow
    class="pull"
    flat
    :title="title"
    @click="work.show(pr)"
    @dblclick="github.open(pr.url)"
    @contextmenu.prevent.stop="openPullRequestMenu(pr, $event.clientX, $event.clientY)"
  >
    <AvatarImg :login="pr.author" :host="github.status?.repo?.host" :size="0.875" />
    <span class="number muted">{{ github.words.sign }}{{ pr.number }}</span>
    <RowName>{{ pr.title }}</RowName>
    <RowBadge v-if="pr.fork" :title="t('forge.forkTitle', { head: pr.head, branch: forkBranch(pr) })">{{ t("forge.fork") }}</RowBadge>
    <RowBadge v-if="pr.draft">{{ t("sidebar.pull.draft") }}</RowBadge>
    <ReviewBadge :review="pr.review ?? 'none'" />
    <ChecksSummaryDot v-if="checks" :checks="checks" />
  </SidebarRow>
</template>

<style scoped>
.number {
  flex: none;
  font-size: var(--fs-xs);
  font-variant-numeric: tabular-nums;
}
</style>
