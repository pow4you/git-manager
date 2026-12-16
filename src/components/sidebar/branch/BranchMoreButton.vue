<script setup lang="ts">
// Element: "..." on a branch row, shown on hover: opens the branch menu.
import type { Branch } from "@/api";
import { t } from "@/i18n";
import { openBranchMenu } from "@/menus";
import Button from "@/components/ui/Button.vue";

defineProps<{ branch: Branch }>();
</script>

<template>
  <!-- Hidden until the row is hovered. -->
  <Button
    variant="quiet"
    class="more hidden group-hover/row:inline-flex py-0 px-5 text-10 leading-[1rem]"
    :title="t('sidebar.more')"
    @click.stop="openBranchMenu(branch, $event.clientX, $event.clientY)"
  >
    ...
  </Button>
</template>
