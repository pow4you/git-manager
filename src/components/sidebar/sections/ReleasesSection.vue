<script setup lang="ts">
// Box: the Releases section: the repository's releases on its forge, newest first, drafts
// marked, each folding open to its files; + makes one from a tag.
import { t } from "@/i18n";
import { useForgeVM } from "@/viewmodels/forge";
import { releaseKey } from "@/stores/releaseFiles";
import EmptyNote from "../list/EmptyNote.vue";
import ReleaseFileRow from "../rows/ReleaseFileRow.vue";
import ReleaseRow from "../rows/ReleaseRow.vue";
import SidebarSection from "./SidebarSection.vue";
import AddButton from "@/components/ui/AddButton.vue";

const forge = useForgeVM();
</script>

<template>
  <SidebarSection id="releases" :title="t('sidebar.sections.releases')" :count="forge.shownReleases.length">
    <template #actions>
      <!-- A release from a tag, notes drafted from its commits. -->
      <AddButton :title="t('forge.newRelease')" :label="t('forge.newReleaseLabel')" @click="forge.newRelease()" />
    </template>
    <template v-for="r in forge.shownReleases" :key="releaseKey(r)">
      <ReleaseRow :release="r" />
      <template v-if="forge.filesOpen(r)">
        <ReleaseFileRow v-for="f in r.files" :key="f.id" :release="r" :file="f" />
      </template>
    </template>
    <EmptyNote v-if="forge.shownReleases.length === 0">
      {{ forge.filtering ? t("sidebar.empty.noMatches") : t("sidebar.empty.releases") }}
    </EmptyNote>
  </SidebarSection>
</template>
