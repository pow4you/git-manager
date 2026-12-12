<script setup lang="ts">
// Element: a lock on branches that should not get direct commits.
import { LockIcon } from "lucide-vue-next";
import type { Branch } from "@/api";
import { t } from "@/i18n";
import { useRepoStore } from "@/stores/repo";

defineProps<{ branch: Branch }>();
const repo = useRepoStore();
</script>

<template>
  <LockIcon
    v-if="repo.roles?.protected.has(branch.branch)"
    class="lock"
    :size="11"
    :aria-label="t('sidebar.protected')"
    :title="t('sidebar.protectedTitle')"
  />
</template>

<style scoped>
.lock {
  flex: none;
  color: var(--text-muted);
}
</style>
