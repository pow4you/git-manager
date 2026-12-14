<script setup lang="ts">
// Element: "..." on a branch row, shown on hover: opens the branch menu.
import type { Branch } from "@/api";
import { t } from "@/i18n";
import { openBranchMenu } from "@/menus";

defineProps<{ branch: Branch }>();
</script>

<template>
  <button class="more" :title="t('sidebar.more')" @click.stop="openBranchMenu(branch, $event.clientX, $event.clientY)">
    ...
  </button>
</template>

<style scoped>
/* Hidden until the row is hovered; the row shows it. */
.more {
  display: none;
  padding: 0 var(--s5);
  font-size: var(--fs-xs);
  line-height: 1rem;
  border-color: transparent;
  background: transparent;
}
</style>
