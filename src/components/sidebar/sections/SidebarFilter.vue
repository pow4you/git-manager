<script setup lang="ts">
// Box: the filter over every section, with the button for the sidebar's menu (which sections
// show, restoring their heights). Escape clears it.
import { EllipsisIcon, SearchIcon, XIcon } from "lucide-vue-next";
import { t } from "@/i18n";
import { openSectionsMenu } from "@/menus";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import IconButton from "@/components/ui/IconButton.vue";

const sections = useSidebarSectionsStore();

function openMenu(e: MouseEvent) {
  const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
  openSectionsMenu(box.left, box.bottom + 4);
}
</script>

<template>
  <div class="flex shrink-0 items-center gap-3 py-5 pr-8 pl-13">
    <label class="flex flex-1 items-center gap-3 min-w-0 h-row pr-3 pl-5 border border-border rounded-8 bg-bg focus-within:border-accent">
      <SearchIcon :size="13" aria-hidden="true" class="shrink-0 text-muted" />
      <input
        v-model="sections.filter"
        class="flex-1 min-w-0 p-0 border-0 bg-transparent text-12 focus-visible:outline-none"
        :placeholder="t('sidebar.filter.placeholder')"
        :aria-label="t('sidebar.filter.placeholder')"
        spellcheck="false"
        @keydown.esc="sections.filter = ''"
      />
      <IconButton v-if="sections.filter" class="size-[1.125rem]" :title="t('sidebar.filter.clear')" @click="sections.filter = ''">
        <XIcon :size="12" aria-hidden="true" />
      </IconButton>
    </label>
    <IconButton :title="t('sidebar.sectionsMenu')" @click="openMenu"><EllipsisIcon :size="14" aria-hidden="true" /></IconButton>
  </div>
</template>
