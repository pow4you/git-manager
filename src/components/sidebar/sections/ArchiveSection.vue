<script setup lang="ts">
// Box: the Archive section: deleted branches, dropped stashes and commits left on a detached HEAD,
// newest first, kept for the days set in Settings › General. Reloaded with the branches and stashes.
import { t } from "@/i18n";
import { useUndoVM } from "@/viewmodels/undo";
import ArchiveRow from "../rows/ArchiveRow.vue";
import EmptyNote from "../list/EmptyNote.vue";
import SidebarSection from "./SidebarSection.vue";

const undo = useUndoVM();
undo.followArchive();
</script>

<template>
  <SidebarSection id="archive" :title="t('sidebar.sections.archive')" :count="undo.shown.length">
    <ArchiveRow v-for="i in undo.shown" :key="i.refName" :item="i" />
    <EmptyNote v-if="undo.shown.length === 0">
      {{ undo.filtering ? t("sidebar.empty.noMatches") : t("sidebar.empty.archive") }}
    </EmptyNote>
  </SidebarSection>
</template>
