<script setup lang="ts">
// Element: shows or hides the branches under a parent branch.
import { computed } from "vue";
import { t } from "@/i18n";
import { useSidebarStore } from "@/stores/sidebar";
import FoldChevron from "@/components/ui/tree/FoldChevron.vue";
import Button from "@/components/ui/Button.vue";

const props = defineProps<{ branch: string; under: number }>();
const sidebar = useSidebarStore();

const open = computed(() => !sidebar.folded.has(props.branch));
const title = computed(() =>
  open.value
    ? t("sidebar.hideUnder", { branch: props.branch })
    : t("sidebar.showUnder", { branch: props.branch }, props.under),
);
</script>

<template>
  <Button
    variant="quiet"
    class="toggle p-0 border-0 group/fold hover:enabled:bg-transparent"
    :aria-expanded="open"
    :title="title"
    @click.stop="sidebar.toggleFold(branch)"
    @pointerdown.stop
  >
    <FoldChevron class="group-hover/fold:text-fg" :open="open" />
  </Button>
</template>
