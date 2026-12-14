<script setup lang="ts">
// Element: shows or hides the branches under a parent branch.
import { ChevronRightIcon } from "lucide-vue-next";
import { computed } from "vue";
import { t } from "@/i18n";
import { useSidebarStore } from "@/stores/sidebar";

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
    class="fold"
    :class="{ open }"
    :aria-expanded="open"
    :title="title"
    @click.stop="sidebar.toggleFold(branch)"
    @pointerdown.stop
  >
    <ChevronRightIcon :size="12" aria-hidden="true" />
  </button>
</template>

<style scoped>
.fold {
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 0.875rem;
  height: 0.875rem;
  margin-right: calc(var(--s2) * -1);
  padding: 0;
  border: none;
  background: none;
  color: var(--text-muted);
}

.fold:hover {
  color: var(--text);
}

.fold svg {
  transition: transform 0.12s ease;
}

.fold.open svg {
  transform: rotate(90deg);
}
</style>
