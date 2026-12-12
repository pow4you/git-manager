<script setup lang="ts">
// Box: the repository dropdown: the current repository, and the list to switch, add or remove.
import Dropdown from "@/components/ui/Dropdown.vue";
import RepoMenu from "./RepoMenu.vue";
import RepoSwitcherButton from "./RepoSwitcherButton.vue";
</script>

<template>
  <Dropdown>
    <template #button><RepoSwitcherButton /></template>
    <RepoMenu />
  </Dropdown>
</template>
