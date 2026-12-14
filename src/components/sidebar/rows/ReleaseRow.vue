<script setup lang="ts">
// Box: one release: its title, marks for a draft or pre-release, and its date. Click shows its
// tag's commit in History, double-click opens it on the forge, right-click opens its menu
// (Publish, Delete draft).
import { computed } from "vue";
import type { Release } from "@/api";
import { relativeTime } from "@/api";
import { isoSecs } from "@/forgeTime";
import { t } from "@/i18n";
import { openReleaseMenu } from "@/menus";
import { useGithubStore } from "@/stores/github";
import { useHistoryStore } from "@/stores/history";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import { useTagsStore } from "@/stores/tags";
import RowName from "@/components/ui/RowName.vue";
import RowBadge from "./RowBadge.vue";
import SidebarRow from "./SidebarRow.vue";

const props = defineProps<{ release: Release }>();
const github = useGithubStore();
const history = useHistoryStore();
const repo = useRepoStore();
const notices = useNoticesStore();
const tags = useTagsStore();

const when = computed(() => {
  const s = isoSecs(props.release.date);
  return s === null ? "" : relativeTime(s);
});
const title = computed(() =>
  [
    t("forge.release.title", { name: props.release.name, tag: props.release.tag, when: when.value }),
    t("forge.release.openHint", { ...github.words }),
  ].join("\n"),
);

function show() {
  const hash = tags.rows.find((r) => r.name === props.release.tag)?.hash;
  if (hash && repo.graph?.rows.some((r) => r.hash === hash)) history.selectAndReveal(hash);
  else notices.fail(t("history.olderThanLoaded", { branch: props.release.tag }));
}
</script>

<template>
  <SidebarRow
    class="release"
    flat
    :title="title"
    @click="show"
    @dblclick="github.open(release.url)"
    @contextmenu.prevent.stop="openReleaseMenu(release, $event.clientX, $event.clientY)"
  >
    <RowName>{{ release.name }}</RowName>
    <RowBadge v-if="release.draft" tone="warn" :title="t('forge.release.draftTitle')">{{ t("forge.release.draft") }}</RowBadge>
    <RowBadge v-if="release.prerelease" tone="tag">{{ t("forge.release.prerelease") }}</RowBadge>
    <span class="when muted">{{ when }}</span>
  </SidebarRow>
</template>

<style scoped>
.when {
  flex: none;
  font-size: var(--fs-xs);
}
</style>
