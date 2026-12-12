<script setup lang="ts">
// Element: the checked-out branch (or "detached at ...", "x (rebasing)"); a click opens the list.
import { ChevronDownIcon } from "lucide-vue-next";
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { useDropdown } from "@/components/ui/dropdown";

const operations = useOperationsStore();
const dropdown = useDropdown();
</script>

<template>
  <button class="current" :title="t('toolbar.branch.title', { branch: operations.headLabel })" @click="dropdown?.toggle()">
    <span class="label muted">{{ t("toolbar.branch.label") }}</span>
    <span class="name">{{ operations.headLabel }}</span>
    <ChevronDownIcon class="caret muted" :size="14" :stroke-width="2" aria-hidden="true" />
  </button>
</template>

<style scoped>
.current {
  display: flex;
  align-items: baseline;
  gap: 0.5rem;
  max-width: 22rem;
  min-width: 0;
  border-color: transparent;
  background: transparent;
}

.label {
  font-size: 0.6875rem;
  white-space: nowrap;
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
  align-self: center;
}
</style>
