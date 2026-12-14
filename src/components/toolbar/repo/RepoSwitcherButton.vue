<script setup lang="ts">
// Element: the open repository's name; a click opens the repository list.
import { ChevronDownIcon } from "lucide-vue-next";
import { t } from "@/i18n";
import { useReposStore } from "@/stores/repos";
import { useDropdown } from "@/components/ui/dropdown";
import ToolbarButton from "../ToolbarButton.vue";

const repos = useReposStore();
const dropdown = useDropdown();
</script>

<template>
  <ToolbarButton
    class="current"
    :open="dropdown?.open.value ?? false"
    @click="dropdown?.toggle()"
  >
    <template #lead><span class="label">{{ t("toolbar.repo.label") }}</span></template>
    <span class="name">{{ repos.current?.name ?? t("toolbar.repo.none") }}</span>
    <template #trail><ChevronDownIcon class="caret" :size="14" :stroke-width="2" aria-hidden="true" /></template>
  </ToolbarButton>
</template>

<style scoped>
/* Toolbar padding (13 px) + gap (8 px) + this = the sidebar edge, where the next separator sits. */
.current {
  width: calc(var(--sidebar-width) - var(--s13) - var(--s8));
}

.label {
  flex: none;
  /* The label goes first when the toolbar runs out of room. */
  font-size: var(--fs-xs);
  font-weight: 400;
  color: var(--text-muted);
}

.name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  font-weight: 600;
}

.caret {
  flex: none;
  margin-left: auto;
  opacity: 0.7;
}

@container toolbar (max-width: 60rem) {
  .label {
    display: none;
  }
}
</style>
