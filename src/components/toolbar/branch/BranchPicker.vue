<script setup lang="ts">
// Box: a filter field, local branches (most recent first, the checked-out one on top), remote
// branches that have no local branch yet, and New branch. Up, Down and Enter pick from the list.
import { computed, nextTick, ref } from "vue";
import type { Branch } from "@/api";
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import { useRepoStore } from "@/stores/repo";
import { useDropdown } from "@/components/ui/dropdown";
import FilterInput from "@/components/ui/FilterInput.vue";
import BranchPickerItem from "./BranchPickerItem.vue";
import NewBranchMenuButton from "./NewBranchMenuButton.vue";

const operations = useOperationsStore();
const repo = useRepoStore();
const dropdown = useDropdown();

const filter = ref("");
const active = ref(0);
const list = ref<HTMLElement | null>(null);

const matches = (name: string) => name.toLowerCase().includes(filter.value.trim().toLowerCase());

const local = computed(() =>
  (repo.branchInfo?.branches ?? [])
    .filter((b) => b.kind === "local" && matches(b.branch))
    .sort((a, b) => Number(b.isHead) - Number(a.isHead) || b.lastCommit - a.lastCommit),
);
/** Switching to one of these creates a local branch that tracks it. */
const remote = computed(() => {
  const all = repo.branchInfo?.branches ?? [];
  const locals = new Set(all.filter((b) => b.kind === "local").map((b) => b.branch));
  return all
    .filter((b) => b.kind === "remote" && b.branch !== "HEAD" && !locals.has(b.branch) && matches(b.name))
    .sort((a, b) => b.lastCommit - a.lastCommit);
});
const items = computed<Branch[]>(() => [...local.value, ...remote.value]);

function pick(b: Branch) {
  dropdown?.close();
  if (!b.isHead) operations.switchTo(b.branch);
}

function onKey(e: KeyboardEvent) {
  const n = items.value.length;
  if (e.key === "ArrowDown" && n) active.value = (active.value + 1) % n;
  else if (e.key === "ArrowUp" && n) active.value = (active.value - 1 + n) % n;
  else if (e.key === "Enter" && items.value[active.value]) pick(items.value[active.value]);
  else return;
  e.preventDefault();
  void nextTick(() => list.value?.querySelector(".item.focus")?.scrollIntoView({ block: "nearest" }));
}
</script>

<template>
  <div class="menu">
    <FilterInput
      v-model="filter"
      class="filter"
      :placeholder="t('toolbar.branch.filter')"
      @input="active = 0"
      @keydown="onKey"
    />
    <div ref="list" class="list">
      <h4 v-if="local.length">{{ t("toolbar.branch.local") }}</h4>
      <BranchPickerItem
        v-for="(b, i) in local"
        :key="b.fullRef"
        :branch="b"
        :focused="i === active"
        @click="pick(b)"
        @mousemove="active = i"
      />
      <h4 v-if="remote.length">{{ t("toolbar.branch.remote") }}</h4>
      <BranchPickerItem
        v-for="(b, i) in remote"
        :key="b.fullRef"
        :branch="b"
        :focused="local.length + i === active"
        @click="pick(b)"
        @mousemove="active = local.length + i"
      />
      <div v-if="!items.length" class="none muted">{{ t("toolbar.branch.noMatch") }}</div>
    </div>
    <div class="footer">
      <NewBranchMenuButton />
    </div>
  </div>
</template>

<style scoped>
.menu {
  position: absolute;
  top: calc(100% + 0.25rem);
  left: 0.5rem;
  z-index: 20;
  display: flex;
  flex-direction: column;
  width: min(22rem, 96vw);
  max-height: 60vh;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  box-shadow: var(--shadow-pop);
  padding: 0.25rem;
}

.filter {
  margin: 0.125rem 0.125rem 0.25rem;
}

.list {
  min-height: 0;
  overflow: auto;
}

h4 {
  margin: 0.375rem 0.5rem 0.125rem;
  font-size: 0.6875rem;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  color: var(--text-muted);
}

.none {
  padding: 0.375rem 0.5rem;
}

.footer {
  display: flex;
  gap: 0.375rem;
  border-top: 0.0625rem solid var(--border);
  margin-top: 0.25rem;
  padding: 0.375rem 0.25rem 0.125rem;
}
</style>
