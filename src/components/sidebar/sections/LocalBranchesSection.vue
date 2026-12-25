<script setup lang="ts">
// Box: the Local section: local branches, grouped by role under a branch layout. A branch dropped
// on the section outside a folder or branch row moves out of its folder to the top level.
import { ArrowDownWideNarrowIcon } from "@lucide/vue";
import { computed } from "vue";
import type { DropDetail } from "@/drag";
import { t } from "@/i18n";
import { dropIntoFolder, openBranchSortMenu } from "@/menus";
import { useSidebarStore } from "@/stores/sidebar";
import EmptyNote from "../list/EmptyNote.vue";
import LocalSection from "../list/LocalSection.vue";
import SidebarSection from "./SidebarSection.vue";
import AddButton from "@/components/ui/AddButton.vue";
import Button from "@/components/ui/Button.vue";
import { useBranchesVM } from "@/viewmodels/branches";

const sidebar = useSidebarStore();
const branches = useBranchesVM();
const titled = computed(() => sidebar.localSections.length > 1 || sidebar.localSections[0]?.role !== null);
const rows = computed(() => sidebar.localSections.reduce((n, s) => n + s.rows.length + (titled.value ? 1 : 0), 0));

/** The sort menu: recently used, recently committed, by name. Favourites stay on top in every order. */
function openSort(e: MouseEvent) {
  const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
  openBranchSortMenu(box.left, box.bottom + 4);
}
</script>

<template>
  <SidebarSection
    id="local"
    :title="t('sidebar.sections.local')"
    :count="sidebar.local.length"
    :rows="rows"
    data-accept="branch"
    :data-hint-branch="t('sidebar.dropToTop')"
    @gm-drop="dropIntoFolder(($event as CustomEvent<DropDetail>).detail, '')"
  >
    <template #actions>
      <Button
        variant="quiet"
        icon
        class="size-21 text-muted hover:enabled:text-accent"
        :title="t('sidebar.sort.button')"
        :aria-label="t('sidebar.sort.button')"
        @click="openSort"
      >
        <ArrowDownWideNarrowIcon :size="13" aria-hidden="true" />
      </Button>
      <AddButton :title="t('sidebar.newBranch')" :label="t('sidebar.newBranchLabel')" @click="branches.newBranch()" />
    </template>
    <LocalSection v-for="sec in sidebar.localSections" :key="sec.role ?? 'local'" :section="sec" :titled="titled" />
    <EmptyNote v-if="sidebar.filtering && sidebar.local.length === 0">{{ t("sidebar.empty.noMatches") }}</EmptyNote>
  </SidebarSection>
</template>
