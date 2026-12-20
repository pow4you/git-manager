<script setup lang="ts">
// Box: one release: its title, marks for a draft or pre-release, and its date; one with files
// folds open to them (how many shows while folded); a dot shows the build its tag started.
// Click shows its tag's commit in History, double-click opens it on the forge, right-click opens
// its menu (Publish, Delete draft).
import { computed } from "vue";
import { relativeTime } from "@/format";
import type { Release } from "@/gateway/forge";
import { isoSecs } from "@/forgeTime";
import { t } from "@/i18n";
import { openReleaseMenu } from "@/menus";
import { useForgeVM } from "@/viewmodels/forge";
import ItemCount from "@/components/ui/ItemCount.vue";
import RowName from "@/components/ui/RowName.vue";
import ReleaseFoldToggle from "./ReleaseFoldToggle.vue";
import ReleaseRunDot from "./ReleaseRunDot.vue";
import RowBadge from "./RowBadge.vue";
import SidebarRow from "./SidebarRow.vue";

const props = defineProps<{ release: Release }>();
const forge = useForgeVM();
/** The fold column shows on every row once any release has files, so the names line up. */
const anyFiles = computed(() => !!forge.status?.releases?.some((r) => r.files.length));

const when = computed(() => {
  const s = isoSecs(props.release.date);
  return s === null ? "" : relativeTime(s);
});
const title = computed(() =>
  [
    t("forge.release.title", { name: props.release.name, tag: props.release.tag, when: when.value }),
    t("forge.release.openHint", { ...forge.words }),
  ].join("\n"),
);
</script>

<template>
  <SidebarRow
    class="release"
    :flat="!anyFiles"
    :title="title"
    @click="forge.showRelease(release)"
    @dblclick="forge.open(release.url)"
    @contextmenu.prevent.stop="openReleaseMenu(release, $event.clientX, $event.clientY)"
  >
    <template v-if="release.files.length" #fold><ReleaseFoldToggle :release="release" /></template>
    <RowName>{{ release.name }}</RowName>
    <RowBadge v-if="release.draft" tone="warn" :title="t('forge.release.draftTitle')">{{ t("forge.release.draft") }}</RowBadge>
    <RowBadge v-if="release.prerelease" tone="tag">{{ t("forge.release.prerelease") }}</RowBadge>
    <ItemCount v-if="release.files.length && !forge.filesOpen(release)" :count="release.files.length" />
    <ReleaseRunDot v-if="release.runs?.length" :release="release" />
    <span class="when shrink-0 text-10 text-muted">{{ when }}</span>
  </SidebarRow>
</template>
