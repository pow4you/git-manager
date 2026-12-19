<script setup lang="ts">
// Box: the Archive section: deleted branches, dropped stashes and commits left on a detached HEAD,
// newest first, kept for the days set in Settings › General. Reloaded with the branches and stashes.
import { computed, watch } from "vue";
import { t } from "@/i18n";
import { useArchiveStore } from "@/stores/archive";
import { useRepoStore } from "@/stores/repo";
import { useSettingsStore } from "@/stores/settings";
import { filterList } from "@/stores/sidebar";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import ArchiveRow from "../rows/ArchiveRow.vue";
import EmptyNote from "../list/EmptyNote.vue";
import SidebarSection from "./SidebarSection.vue";

const archive = useArchiveStore();
const repo = useRepoStore();
const settings = useSettingsStore();
const sections = useSidebarSectionsStore();

watch(() => [repo.branchInfo, repo.stashes, settings.values.archiveDays], () => void archive.load(), { immediate: true });

const shown = computed(() => filterList(sections.filter, archive.items, (i) => `${i.name} ${i.subject}`));
</script>

<template>
  <SidebarSection id="archive" :title="t('sidebar.sections.archive')" :count="shown.length">
    <ArchiveRow v-for="i in shown" :key="i.refName" :item="i" />
    <EmptyNote v-if="shown.length === 0">
      {{ sections.filter.trim() ? t("sidebar.empty.noMatches") : t("sidebar.empty.archive") }}
    </EmptyNote>
  </SidebarSection>
</template>
