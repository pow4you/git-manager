<script setup lang="ts">
// Box: the Archive section: deleted branches, dropped stashes and commits left on a detached HEAD,
// newest first, with a button for the timeline. Kept for the days set in Settings › General. Reloaded with the branches and stashes.
import { HistoryIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import { useUndoVM } from "@/viewmodels/undo";
import ArchiveRow from "../rows/ArchiveRow.vue";
import EmptyNote from "../list/EmptyNote.vue";
import SidebarSection from "./SidebarSection.vue";

const undo = useUndoVM();
undo.followArchive();
</script>

<template>
  <SidebarSection id="archive" :title="t('sidebar.sections.archive')" :count="undo.shown.length">
    <template #actions>
      <Button
        variant="quiet"
        icon
        class="size-21 -mr-5 text-muted hover:enabled:text-accent"
        :title="t('sidebar.archive.timelineTitle')"
        :aria-label="t('sidebar.archive.timeline')"
        @click.stop="useDialogsStore().open('timeline', { tab: 'back' })"
      >
        <HistoryIcon :size="13" aria-hidden="true" />
      </Button>
    </template>
    <ArchiveRow v-for="i in undo.shown" :key="i.refName" :item="i" />
    <EmptyNote v-if="undo.shown.length === 0">
      {{ undo.filtering ? t("sidebar.empty.noMatches") : t("sidebar.empty.archive") }}
    </EmptyNote>
  </SidebarSection>
</template>
