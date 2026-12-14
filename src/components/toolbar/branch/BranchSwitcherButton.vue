<script setup lang="ts">
// Element: the checked-out branch (or "detached at ...", "x (rebasing)"); a click opens the
// branch picker.
import { ChevronDownIcon } from "lucide-vue-next";
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { usePickerStore } from "@/stores/picker";
import { shortcutLabel } from "@/shortcuts";

const operations = useOperationsStore();
const picker = usePickerStore();
</script>

<template>
  <button class="current" :title="t('toolbar.branch.title', { branch: operations.headLabel, shortcut: shortcutLabel('branchPicker') })" @click="picker.toggle()">
    <span class="label muted">{{ t("toolbar.branch.label") }}</span>
    <span class="name">{{ operations.headLabel }}</span>
    <ChevronDownIcon class="caret muted" :size="14" :stroke-width="2" aria-hidden="true" />
  </button>
</template>

<style scoped>
.current {
  display: flex;
  align-items: baseline;
  gap: var(--s8);
  max-width: 22rem;
  min-width: 0;
  border-color: transparent;
  background: transparent;
}

.label {
  font-size: var(--fs-xs);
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
