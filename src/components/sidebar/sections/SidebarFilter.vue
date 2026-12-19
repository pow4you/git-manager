<script setup lang="ts">
// Box: the filter over every section, with the button for the sidebar's menu (which sections
// show, restoring their heights). Escape clears it.
import { EllipsisIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { openSectionsMenu } from "@/menus";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import FilterInput from "@/components/ui/FilterInput.vue";
import IconButton from "@/components/ui/IconButton.vue";

const sections = useSidebarSectionsStore();

function openMenu(e: MouseEvent) {
  const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
  openSectionsMenu(box.left, box.bottom + 4);
}
</script>

<template>
  <div class="flex shrink-0 items-center gap-3 py-5 pr-8 pl-13">
    <FilterInput v-model="sections.filter" class="flex-1" :placeholder="t('sidebar.filter.placeholder')" @keydown.esc="sections.filter = ''" />
    <IconButton :title="t('sidebar.sectionsMenu')" @click="openMenu"><EllipsisIcon :size="14" aria-hidden="true" /></IconButton>
  </div>
</template>
