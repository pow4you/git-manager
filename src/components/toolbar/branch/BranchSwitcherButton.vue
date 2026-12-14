<script setup lang="ts">
// Element: the checked-out branch (or "detached at ...", "x (rebasing)"); a click opens the
// branch picker.
import { ChevronDownIcon } from "lucide-vue-next";
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { usePickerStore } from "@/stores/picker";
import { shortcutLabel } from "@/shortcuts";
import ToolbarButton from "../ToolbarButton.vue";

const operations = useOperationsStore();
const picker = usePickerStore();
</script>

<template>
  <ToolbarButton
    class="current"
    :open="picker.open"
    :title="t('toolbar.branch.title', { branch: operations.headLabel, shortcut: shortcutLabel('branchPicker') })"
    @click="picker.toggle()"
  >
    <template #lead><span class="label">{{ t("toolbar.branch.label") }}</span></template>
    <span class="name">{{ operations.headLabel }}</span>
    <template #trail><ChevronDownIcon class="caret" :size="14" :stroke-width="2" aria-hidden="true" /></template>
  </ToolbarButton>
</template>

<style scoped>
.current {
  flex: 0 1 auto;
  max-width: 22rem;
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
  opacity: 0.7;
}

@container toolbar (max-width: 60rem) {
  .label {
    display: none;
  }
}
</style>
