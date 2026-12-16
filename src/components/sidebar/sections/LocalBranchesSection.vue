<script setup lang="ts">
// Box: the Local section: local branches, grouped by role under a branch layout. A branch dropped
// on the section outside a folder or branch row moves out of its folder to the top level.
import { ArrowDownWideNarrowIcon } from "lucide-vue-next";
import { computed } from "vue";
import type { DropDetail } from "@/drag";
import { t } from "@/i18n";
import { dropIntoFolder, openBranchSortMenu } from "@/menus";
import { useSidebarStore } from "@/stores/sidebar";
import EmptyNote from "../list/EmptyNote.vue";
import LocalSection from "../list/LocalSection.vue";
import SidebarSection from "./SidebarSection.vue";
import { useOperationsStore } from "@/stores/operations";
import AddButton from "@/components/ui/AddButton.vue";
import Button from "@/components/ui/Button.vue";

const sidebar = useSidebarStore();
const operations = useOperationsStore();
const titled = computed(() => sidebar.localSections.length > 1 || sidebar.localSections[0]?.role !== null);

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
      <AddButton :title="t('sidebar.newBranch')" :label="t('sidebar.newBranchLabel')" @click="operations.newBranch()" />
    </template>
    <LocalSection v-for="sec in sidebar.localSections" :key="sec.role ?? 'local'" :section="sec" :titled="titled" />
    <EmptyNote v-if="sidebar.filtering && sidebar.local.length === 0">{{ t("sidebar.empty.noMatches") }}</EmptyNote>
  </SidebarSection>
</template>
