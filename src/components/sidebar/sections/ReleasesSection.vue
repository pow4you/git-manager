<script setup lang="ts">
// Box: the Releases section: the repository's releases on its forge, newest first, drafts
// marked; + makes one from a tag.
import { computed } from "vue";
import { t } from "@/i18n";
import { useGithubStore } from "@/stores/github";
import { filterList } from "@/stores/sidebar";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import EmptyNote from "../list/EmptyNote.vue";
import NewReleaseButton from "../list/NewReleaseButton.vue";
import ReleaseRow from "../rows/ReleaseRow.vue";
import SidebarSection from "./SidebarSection.vue";

const github = useGithubStore();
const sections = useSidebarSectionsStore();
const shown = computed(() => filterList(sections.filter, github.status?.releases ?? [], (r) => `${r.name} ${r.tag}`));
</script>

<template>
  <SidebarSection id="releases" :title="t('sidebar.sections.releases')" :count="shown.length">
    <template #actions><NewReleaseButton /></template>
    <ReleaseRow v-for="r in shown" :key="`${r.id}-${r.tag}`" :release="r" />
    <EmptyNote v-if="shown.length === 0">
      {{ sections.filter.trim() ? t("sidebar.empty.noMatches") : t("sidebar.empty.releases") }}
    </EmptyNote>
  </SidebarSection>
</template>
