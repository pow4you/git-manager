<script setup lang="ts">
// Box: the last error, until dismissed, with a link to the git command behind it in the Git log.
import { ref, watch } from "vue";
import type { GitCall } from "@/api";
import { t } from "@/i18n";
import { useGitLogStore } from "@/stores/gitLog";
import { useNoticesStore } from "@/stores/notices";
import DismissButton from "@/components/ui/DismissButton.vue";

const notices = useNoticesStore();
const gitLog = useGitLogStore();
const failed = ref<GitCall | null>(null);

watch(
  () => notices.errorAt,
  async (at) => {
    failed.value = null;
    if (!notices.error) return;
    await gitLog.load(true);
    if (notices.errorAt === at) failed.value = gitLog.failureAt(at);
  },
);
</script>

<template>
  <div v-if="notices.error" class="error-bar">
    <span>{{ notices.error }}</span>
    <span class="actions">
      <button v-if="failed" class="link" @click="gitLog.showCall(failed)">{{ t("gitLog.showInLog") }}</button>
      <DismissButton @click="notices.clearError" />
    </span>
  </div>
</template>

<style scoped>
.error-bar {
  display: flex;
  justify-content: space-between;
  gap: var(--s13);
  padding: var(--s5) var(--s13);
  color: var(--danger);
  border-bottom: 0.0625rem solid var(--border);
  white-space: pre-wrap;
  user-select: text;
}

.actions {
  display: flex;
  flex: none;
  align-items: flex-start;
  gap: var(--s8);
}
</style>
