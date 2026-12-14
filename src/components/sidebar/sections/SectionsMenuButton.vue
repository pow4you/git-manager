<script setup lang="ts">
// Element: opens the sidebar's menu: which sections show, and restoring their heights.
import { EllipsisIcon } from "lucide-vue-next";
import { t } from "@/i18n";
import { openSectionsMenu } from "@/menus";
import IconButton from "@/components/ui/IconButton.vue";

function open(e: MouseEvent) {
  const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
  openSectionsMenu(box.left, box.bottom + 4);
}
</script>

<template>
  <IconButton :title="t('sidebar.sectionsMenu')" @click="open"><EllipsisIcon :size="14" aria-hidden="true" /></IconButton>
</template>
