<script setup lang="ts">
// Element: shows or hides the branches under a parent branch.
import { computed } from "vue";
import { t } from "@/i18n";
import { useSidebarStore } from "@/stores/sidebar";
import FoldChevron from "@/components/ui/tree/FoldChevron.vue";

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
  <button
    class="toggle"
    :aria-expanded="open"
    :title="title"
    @click.stop="sidebar.toggleFold(branch)"
    @pointerdown.stop
  >
    <FoldChevron :open="open" />
  </button>
</template>

<style scoped>
.toggle {
  display: inline-flex;
  padding: 0;
  border: none;
  background: none;
}

.toggle:hover :deep(.fold) {
  color: var(--text);
}
</style>
