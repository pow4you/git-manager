<script setup lang="ts">
// Box: the last error, until dismissed, with a link to the git command behind it in the Git log,
// and Remove lock file when a git program that stopped left its lock file behind.
import { ref, watch } from "vue";
import type { GitCall } from "@/api";
import { shownError } from "@/api";
import { t } from "@/i18n";
import { useGitLogStore } from "@/stores/gitLog";
import { useNoticesStore } from "@/stores/notices";
import DismissButton from "@/components/ui/DismissButton.vue";
import Button from "@/components/ui/Button.vue";
import RemoveLockButton from "@/components/ui/RemoveLockButton.vue";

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
  <div v-if="notices.error" class="flex justify-between gap-13 py-5 px-13 text-danger border-b border-border whitespace-pre-wrap select-text animate-arrive">
    <span class="flex flex-col items-start gap-5">
      <span>{{ shownError(notices.error) }}</span>
      <RemoveLockButton :error="notices.error" />
    </span>
    <span class="flex shrink-0 items-start gap-8">
      <Button v-if="failed" variant="link" @click="gitLog.showCall(failed)">{{ t("gitLog.showInLog") }}</Button>
      <DismissButton @click="notices.clearError" />
    </span>
  </div>
</template>
