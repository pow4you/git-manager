<script setup lang="ts">
// Element: takes a repository off the list; the folder stays as it is.
import type { RepoEntry } from "@/api";
import { t } from "@/i18n";
import { useReposStore } from "@/stores/repos";

defineProps<{ repo: RepoEntry }>();
const repos = useReposStore();
</script>

<template>
  <button class="link" :title="t('toolbar.repo.removeTitle')" @click.stop="repos.remove(repo)">
    {{ t("toolbar.repo.remove") }}
  </button>
</template>

<style scoped>
button {
  font-size: var(--fs-sm);
}
</style>
