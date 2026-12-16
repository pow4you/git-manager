<script setup lang="ts">
// Box: the Releases section: the repository's releases on its forge, newest first, drafts
// marked, each folding open to its files; + makes one from a tag.
import { computed } from "vue";
import { t } from "@/i18n";
import { useForgeWorkStore } from "@/stores/forgeWork";
import { useGithubStore } from "@/stores/github";
import { releaseKey, useReleaseFilesStore } from "@/stores/releaseFiles";
import { filterList } from "@/stores/sidebar";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import EmptyNote from "../list/EmptyNote.vue";
import ReleaseFileRow from "../rows/ReleaseFileRow.vue";
import ReleaseRow from "../rows/ReleaseRow.vue";
import SidebarSection from "./SidebarSection.vue";
import AddButton from "@/components/ui/AddButton.vue";

const github = useGithubStore();
const sections = useSidebarSectionsStore();
const files = useReleaseFilesStore();
const work = useForgeWorkStore();
const shown = computed(() => filterList(sections.filter, github.status?.releases ?? [], (r) => `${r.name} ${r.tag}`));
</script>

<template>
  <SidebarSection id="releases" :title="t('sidebar.sections.releases')" :count="shown.length">
    <template #actions>
      <!-- A release from a tag, notes drafted from its commits. -->
      <AddButton :title="t('forge.newRelease')" :label="t('forge.newReleaseLabel')" @click="work.newRelease()" />
    </template>
    <template v-for="r in shown" :key="releaseKey(r)">
      <ReleaseRow :release="r" />
      <template v-if="files.isOpen(r)">
        <ReleaseFileRow v-for="f in r.files" :key="f.id" :release="r" :file="f" />
      </template>
    </template>
    <EmptyNote v-if="shown.length === 0">
      {{ sections.filter.trim() ? t("sidebar.empty.noMatches") : t("sidebar.empty.releases") }}
    </EmptyNote>
  </SidebarSection>
</template>
