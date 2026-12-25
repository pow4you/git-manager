<script setup lang="ts">
// Box: the last error in short, until dismissed, with a way to where it is fixed, a link to the git
// command behind it in the Git log,
// and Remove lock file when a git program that stopped left its lock file behind.
import { computed, ref, watch } from "vue";
import type { GitCall } from "@/api";
import { t } from "@/i18n";
import { useNoticesStore } from "@/stores/notices";
import DismissButton from "@/components/ui/DismissButton.vue";
import Button from "@/components/ui/Button.vue";
import RemoveLockButton from "@/components/ui/RemoveLockButton.vue";
import { useAppVM } from "@/viewmodels/app";
import ErrorMessage from "@/components/ui/ErrorMessage.vue";
import { explain } from "@/problems";
import { useUiStore } from "@/stores/ui";

const notices = useNoticesStore();
const gitLog = useAppVM().gitLog;
const ui = useUiStore();
const way = computed(() => (notices.error ? explain(notices.error).way : null));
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
  <div v-if="notices.error" class="flex justify-between gap-13 py-5 px-13 border-b border-border animate-arrive" role="alert">
    <div class="flex flex-col items-start gap-5 min-w-0">
      <ErrorMessage :error="notices.error" :note="notices.errorNote" />
      <RemoveLockButton :error="notices.error" />
    </div>
    <span class="flex shrink-0 items-start gap-8">
      <Button v-if="way === 'changes' && ui.view !== 'changes'" variant="link" @click="ui.jump('changes')">{{ t("problems.showChanges") }}</Button>
      <Button v-if="way === 'accounts'" variant="link" @click="ui.openSettings('accounts')">{{ t("problems.openAccounts") }}</Button>
      <Button v-if="failed" variant="link" @click="gitLog.showCall(failed)">{{ t("gitLog.showInLog") }}</Button>
      <DismissButton @click="notices.clearError" />
    </span>
  </div>
</template>
