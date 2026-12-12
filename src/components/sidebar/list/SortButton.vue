<script setup lang="ts">
// Element: the sort button in the Local header: opens the sort menu (recently used, recently
// committed, by name). Favourites stay on top in every order.
import { ArrowDownWideNarrowIcon } from "lucide-vue-next";
import { t } from "@/i18n";
import { openBranchSortMenu } from "@/menus";

function open(e: MouseEvent) {
  const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
  openBranchSortMenu(box.left, box.bottom + 4);
}
</script>

<template>
  <button class="sort" :title="t('sidebar.sort.button')" :aria-label="t('sidebar.sort.button')" @click="open">
    <ArrowDownWideNarrowIcon :size="13" aria-hidden="true" />
  </button>
</template>

<style scoped>
.sort {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 1.25rem;
  height: 1.25rem;
  padding: 0;
  border-color: transparent;
  background: transparent;
  color: var(--text-muted);
}

.sort:hover {
  color: var(--accent);
  background: var(--bg-hover);
}
</style>
