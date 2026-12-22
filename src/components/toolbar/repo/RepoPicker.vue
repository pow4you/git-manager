<script setup lang="ts">
// Box: the repository picker: a search field, the repositories (favourites first, then the last
// changed) with their worktrees under them, and below them, always in view, the buttons to add, start or clone one. Up and Down
// move, Enter opens.
import { nextTick, ref, watch } from "vue";
import { t } from "@/i18n";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import FilterInput from "@/components/ui/FilterInput.vue";
import AddExistingButton from "./AddExistingButton.vue";
import CloneRepoButton from "./CloneRepoButton.vue";
import NewRepoButton from "./NewRepoButton.vue";
import RepoMenuItem from "./RepoMenuItem.vue";
import RepoWorktreeItem from "./RepoWorktreeItem.vue";

const repos = useRepositoriesVM();
const picker = repos.picker;
const list = ref<HTMLElement | null>(null);

// Keep the highlighted row in view.
watch(
  () => picker.activePath,
  () => void nextTick(() => list.value?.querySelector("[aria-selected=true]")?.scrollIntoView({ block: "nearest" })),
);

function onKey(e: KeyboardEvent) {
  if (e.key === "ArrowDown") picker.move(1);
  else if (e.key === "ArrowUp") picker.move(-1);
  else if (e.key === "Enter" && picker.activePath) picker.pickActive();
  else return;
  e.preventDefault();
}
</script>

<template>
  <div
    class="menu animate-drop origin-(--reka-popover-content-transform-origin) z-20 flex flex-col w-[min(28rem,96vw)] max-h-[70vh] p-5 bg-bg border border-border rounded-8 shadow-pop"
  >
    <FilterInput
      autofocus
      :model-value="picker.query"
      class="flex-none mt-2 mx-2 mb-5"
      :placeholder="t('toolbar.repo.search')"
      @update:model-value="picker.setQuery"
      @keydown="onKey"
    />
    <div ref="list" class="min-h-0 overflow-auto" role="listbox">
      <template v-for="row in picker.rows" :key="row.repo.path">
        <RepoMenuItem :row="row" :active="row.repo.path === picker.activePath" />
        <RepoWorktreeItem v-for="w in row.worktrees" :key="w.worktree.path" :entry="w" :active="w.worktree.path === picker.activePath" />
      </template>
      <div v-if="!picker.rows.length" class="py-5 px-8 text-muted">
        {{ repos.list.length ? t("toolbar.repo.noMatch") : t("toolbar.repo.empty") }}
      </div>
    </div>
    <div class="flex flex-none gap-5 mt-5 pt-5 px-2 pb-2 border-t border-border">
      <AddExistingButton class="flex-1 px-5" />
      <NewRepoButton short class="flex-1 px-5" />
      <CloneRepoButton class="flex-1 px-5" />
    </div>
  </div>
</template>
