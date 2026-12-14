<script setup lang="ts">
// Element: a branch that can go: picked or not, its name, why (merged or stale), its last commit.
import type { Candidate } from "@/api";
import { relativeTime } from "@/api";
import { t } from "@/i18n";
import { useCleanup } from "./cleanup";

defineProps<{ candidate: Candidate }>();
const c = useCleanup();
</script>

<template>
  <li @click="c.toggle(candidate)">
    <input type="checkbox" :checked="c.isSelected(candidate)" @click.stop="c.toggle(candidate)" />
    <span class="name">{{ candidate.name }}</span>
    <span class="badge" :class="candidate.reason">{{ t(`dialogs.cleanup.reason.${candidate.reason}`) }}</span>
    <span class="muted when">{{ relativeTime(candidate.lastCommit) }}</span>
  </li>
</template>

<style scoped>
.name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.when {
  width: 6.875rem;
  text-align: right;
  font-size: var(--fs-sm);
}
</style>
