<script setup lang="ts">
// Box: the list of repositories, and buttons to add an existing one, start one or clone one.
import { t } from "@/i18n";
import { useReposStore } from "@/stores/repos";
import AddExistingButton from "./AddExistingButton.vue";
import CloneRepoButton from "./CloneRepoButton.vue";
import NewRepoButton from "./NewRepoButton.vue";
import RepoMenuItem from "./RepoMenuItem.vue";

const repos = useReposStore();
</script>

<template>
  <div class="menu">
    <RepoMenuItem v-for="r in repos.list" :key="r.path" :repo="r" />
    <div v-if="repos.list.length === 0" class="none muted">{{ t("toolbar.repo.empty") }}</div>
    <div class="footer">
      <AddExistingButton />
      <NewRepoButton short />
      <CloneRepoButton />
    </div>
  </div>
</template>

<style scoped>
.menu {
  position: absolute;
  top: calc(100% + 0.25rem);
  left: 0;
  z-index: 20;
  width: min(23.75rem, 96vw);
  max-height: 60vh;
  overflow: auto;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  box-shadow: var(--shadow-pop);
  padding: var(--s5);
}

.none {
  padding: var(--s5) var(--s8);
}

.footer {
  display: flex;
  gap: var(--s5);
  border-top: 0.0625rem solid var(--border);
  margin-top: var(--s5);
  padding: var(--s5) var(--s5) var(--s2);
}
</style>
