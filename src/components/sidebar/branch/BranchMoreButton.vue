<script setup lang="ts">
// Element: the ⋯ button on a branch row, shown on hover: opens the branch menu.
import { EllipsisIcon } from "@lucide/vue";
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
    class="more hidden group-hover/row:inline-flex py-0 px-5 text-10 leading-pill"
    :title="t('sidebar.more')"
    :aria-label="t('sidebar.more')"
    @click.stop="openBranchMenu(branch, $event.clientX, $event.clientY)"
  >
    <EllipsisIcon :size="12" aria-hidden="true" />
  </Button>
</template>
