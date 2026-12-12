<script setup lang="ts">
// Box: one repository in the list: name and path; a click opens it, Remove takes it off the list.
import type { RepoEntry } from "@/api";
import { useReposStore } from "@/stores/repos";
import { useDropdown } from "@/components/ui/dropdown";
import RemoveRepoButton from "./RemoveRepoButton.vue";

const props = defineProps<{ repo: RepoEntry }>();
const repos = useReposStore();
const dropdown = useDropdown();

function open() {
  dropdown?.close();
  void repos.open(props.repo);
}
</script>

<template>
  <div class="item" :class="{ active: repo.path === repos.current?.path }" :title="repo.path" @click="open">
    <span class="item-name">{{ repo.name }}</span>
    <span class="item-path muted">{{ repo.path }}</span>
    <RemoveRepoButton class="remove" :repo="repo" />
  </div>
</template>

<style scoped>
.item {
  display: grid;
  grid-template-columns: 1fr auto;
  padding: 0.375rem 0.5rem;
  border-radius: 0.25rem;
  cursor: default;
}

.item:hover {
  background: var(--bg-hover);
}

.item.active .item-name {
  font-weight: 600;
}

.item-path {
  grid-column: 1;
  font-size: 0.6875rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.remove {
  grid-column: 2;
  grid-row: 1 / span 2;
  align-self: center;
  visibility: hidden;
}

.item:hover .remove {
  visibility: visible;
}
</style>
