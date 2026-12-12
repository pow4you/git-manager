<script setup lang="ts">
// Box: the branch dropdown: the current branch, and a filterable list to switch to another.
import Dropdown from "@/components/ui/Dropdown.vue";
import BranchPicker from "./BranchPicker.vue";
import BranchSwitcherButton from "./BranchSwitcherButton.vue";
</script>

<template>
  <Dropdown class="switcher">
    <template #button><BranchSwitcherButton /></template>
    <BranchPicker />
  </Dropdown>
</template>

<style scoped>
.switcher {
  padding-left: 0.5rem;
  border-left: 0.0625rem solid var(--border);
}
</style>
