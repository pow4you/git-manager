<script setup lang="ts">
// Box: the branch dropdown: the current branch, and the branch picker. The picker store opens it
// (Ctrl+B).
import { usePickerStore } from "@/stores/picker";
import Dropdown from "@/components/ui/Dropdown.vue";
import BranchPicker from "./BranchPicker.vue";
import BranchSwitcherButton from "./BranchSwitcherButton.vue";

const picker = usePickerStore();
</script>

<template>
  <Dropdown v-model:open="picker.open" class="switcher">
    <template #button><BranchSwitcherButton /></template>
    <BranchPicker />
  </Dropdown>
</template>

<style scoped>
.switcher {
  padding-left: var(--s8);
  border-left: 0.0625rem solid var(--border);
}
</style>
