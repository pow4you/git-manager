<script setup lang="ts">
// Element: the open repository's name; a click opens the repository list.
import { ChevronDownIcon } from "lucide-vue-next";
import { t } from "@/i18n";
import { useReposStore } from "@/stores/repos";
import { useDropdown } from "@/components/ui/dropdown";

const repos = useReposStore();
const dropdown = useDropdown();
</script>

<template>
  <button class="current" @click="dropdown?.toggle()">
    <span class="label muted">{{ t("toolbar.repo.label") }}</span>
    <span class="name">{{ repos.current?.name ?? t("toolbar.repo.none") }}</span>
    <ChevronDownIcon class="caret muted" :size="14" :stroke-width="2" aria-hidden="true" />
  </button>
</template>

<style scoped>
.current {
  display: flex;
  align-items: baseline;
  gap: var(--s8);
  /* Toolbar padding (13 px) + gap (8 px) + this = the sidebar edge, where the next separator sits. */
  width: calc(var(--sidebar-width) - var(--s13) - var(--s8));
  min-width: 0;
  border-color: transparent;
  background: transparent;
}

.label {
  font-size: var(--fs-xs);
}

.name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: 600;
}

.caret {
  flex: none;
  margin-left: auto;
  align-self: center;
}
</style>
