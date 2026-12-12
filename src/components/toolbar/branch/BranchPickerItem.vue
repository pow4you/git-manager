<script setup lang="ts">
// Element: one branch in the branch list: a check on the checked-out one, its name, and when it
// last had a commit. Clicks and mouse moves fall through to the list.
import { CheckIcon } from "lucide-vue-next";
import { computed } from "vue";
import type { Branch } from "@/api";
import { relativeTime } from "@/api";
import { t } from "@/i18n";

const props = defineProps<{ branch: Branch; focused: boolean }>();

const title = computed(() => {
  const b = props.branch;
  if (b.kind === "remote") return t("toolbar.branch.trackTitle", { branch: b.branch, remote: b.name });
  return b.isHead ? t("toolbar.branch.checkedOut", { branch: b.branch }) : `git switch ${b.branch}`;
});
</script>

<template>
  <div class="item" :class="{ current: branch.isHead, focus: focused }" :title="title">
    <CheckIcon v-if="branch.isHead" class="mark" :size="13" aria-hidden="true" />
    <span v-else class="mark" />
    <span class="item-name">{{ branch.kind === "remote" ? branch.name : branch.branch }}</span>
    <span class="when muted">{{ relativeTime(branch.lastCommit) }}</span>
  </div>
</template>

<style scoped>
.item {
  display: flex;
  align-items: center;
  gap: 0.375rem;
  padding: 0.3125rem 0.5rem;
  border-radius: 0.25rem;
  cursor: default;
}

.item.focus {
  background: var(--bg-hover);
}

.item.current .item-name {
  font-weight: 600;
}

.mark {
  flex: none;
  width: 0.8125rem;
  color: var(--accent);
}

.item-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.when {
  margin-left: auto;
  padding-left: 0.75rem;
  font-size: 0.6875rem;
  white-space: nowrap;
}
</style>
