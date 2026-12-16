<script setup lang="ts">
// Box: the branch dropdown: the checked-out branch (or "detached at ...", "x (rebasing)"), and the
// branch picker. The picker store opens it (Ctrl+B).
import { ChevronDownIcon } from "lucide-vue-next";
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { usePickerStore } from "@/stores/picker";
import { shortcutLabel } from "@/shortcuts";
import Dropdown from "@/components/ui/Dropdown.vue";
import ToolbarButton from "../ToolbarButton.vue";
import BranchPicker from "./BranchPicker.vue";

const operations = useOperationsStore();
const picker = usePickerStore();
</script>

<template>
  <!-- Opening clears the search (picker.show). -->
  <Dropdown :open="picker.open" class="switcher pl-8 border-l border-border" @update:open="(o) => (o ? picker.show() : picker.close())">
    <template #button>
      <ToolbarButton
        class="flex-[0_1_auto] max-w-[22rem]"
        :open="picker.open"
        :title="t('toolbar.branch.title', { branch: operations.headLabel, shortcut: shortcutLabel('branchPicker') })"
      >
        <!-- The label goes first when the toolbar runs out of room. -->
        <template #lead>
          <span class="flex-none text-10 font-normal text-muted @max-[60rem]/toolbar:hidden">{{ t("toolbar.branch.label") }}</span>
        </template>
        <span class="min-w-0 truncate font-semibold">{{ operations.headLabel }}</span>
        <template #trail><ChevronDownIcon class="flex-none opacity-70" :size="14" :stroke-width="2" aria-hidden="true" /></template>
      </ToolbarButton>
    </template>
    <BranchPicker />
  </Dropdown>
</template>
