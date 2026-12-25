<script setup lang="ts">
// Box: the branch dropdown: the checked-out branch (or "detached at ...", "x (rebasing)"), and the
// branch picker. The picker store opens it (Ctrl+B).
import { ChevronDownIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { shortcutLabel } from "@/shortcuts";
import Dropdown from "@/components/ui/Dropdown.vue";
import ToolbarButton from "../ToolbarButton.vue";
import BranchPicker from "./BranchPicker.vue";
import { useBranchesVM } from "@/viewmodels/branches";
import { openHeadMenu } from "@/menus";

const branches = useBranchesVM();
const picker = useBranchesVM().picker;
</script>

<template>
  <!-- Opening clears the search (picker.show). -->
  <Dropdown :open="picker.open" class="switcher pl-8 border-l border-border" @update:open="(o) => (o ? picker.show() : picker.close())">
    <template #button>
      <ToolbarButton
        class="flex-[0_1_auto] max-w-[22rem]"
        :open="picker.open"
        :title="t('toolbar.branch.title', { branch: branches.headLabel, shortcut: shortcutLabel('branchPicker') })"
        @contextmenu.prevent.stop="openHeadMenu($event.clientX, $event.clientY)"
      >
        <!-- The label goes first when the toolbar runs out of room. -->
        <template #lead>
          <span class="flex-none text-10 font-normal text-muted @max-[60rem]/toolbar:hidden">{{ t("toolbar.branch.label") }}</span>
        </template>
        <span class="min-w-0 truncate font-semibold">{{ branches.headLabel }}</span>
        <template #trail><ChevronDownIcon class="flex-none opacity-70" :size="14" :stroke-width="2" aria-hidden="true" /></template>
      </ToolbarButton>
    </template>
    <BranchPicker />
  </Dropdown>
</template>
