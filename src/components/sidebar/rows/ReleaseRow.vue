<script setup lang="ts">
// Box: one release: its title, marks for a draft or pre-release, and its date; one with files
// folds open to them (how many shows while folded); a dot shows the build its tag started.
// Click shows its tag's commit in History, double-click opens it on the forge, right-click opens
// its menu (Publish, Delete draft).
import { computed } from "vue";
import type { Release } from "@/api";
import { relativeTime } from "@/api";
import { isoSecs } from "@/forgeTime";
import { t } from "@/i18n";
import { openReleaseMenu } from "@/menus";
import { useGithubStore } from "@/stores/github";
import { useHistoryStore } from "@/stores/history";
import { useNoticesStore } from "@/stores/notices";
import { useReleaseFilesStore } from "@/stores/releaseFiles";
import { useRepoStore } from "@/stores/repo";
import { useTagsStore } from "@/stores/tags";
import ItemCount from "@/components/ui/ItemCount.vue";
import RowName from "@/components/ui/RowName.vue";
import ReleaseFoldToggle from "./ReleaseFoldToggle.vue";
import ReleaseRunDot from "./ReleaseRunDot.vue";
import RowBadge from "./RowBadge.vue";
import SidebarRow from "./SidebarRow.vue";

const props = defineProps<{ release: Release }>();
const github = useGithubStore();
const history = useHistoryStore();
const repo = useRepoStore();
const notices = useNoticesStore();
const tags = useTagsStore();
const files = useReleaseFilesStore();
/** The fold column shows on every row once any release has files, so the names line up. */
const anyFiles = computed(() => !!github.status?.releases?.some((r) => r.files.length));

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
    :flat="!anyFiles"
    :title="title"
    @click="show"
    @dblclick="github.open(release.url)"
    @contextmenu.prevent.stop="openReleaseMenu(release, $event.clientX, $event.clientY)"
  >
    <template v-if="release.files.length" #fold><ReleaseFoldToggle :release="release" /></template>
    <RowName>{{ release.name }}</RowName>
    <RowBadge v-if="release.draft" tone="warn" :title="t('forge.release.draftTitle')">{{ t("forge.release.draft") }}</RowBadge>
    <RowBadge v-if="release.prerelease" tone="tag">{{ t("forge.release.prerelease") }}</RowBadge>
    <ItemCount v-if="release.files.length && !files.isOpen(release)" :count="release.files.length" />
    <ReleaseRunDot v-if="release.runs?.length" :release="release" />
    <span class="when muted">{{ when }}</span>
  </SidebarRow>
</template>

<style scoped>
.when {
  flex: none;
  font-size: var(--fs-xs);
}
</style>
