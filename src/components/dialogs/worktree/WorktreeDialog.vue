<script setup lang="ts">
// Box: make a worktree: another folder with its own checked-out branch, sharing this repository.
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import DialogCheck from "../shared/DialogCheck.vue";
import { provideWorktree } from "./worktree";
import WorktreeBranchField from "./WorktreeBranchField.vue";
import WorktreeFolderField from "./WorktreeFolderField.vue";

const props = defineProps<{ request: DialogRequest<"worktree"> }>();
const wt = provideWorktree(props.request);
</script>

<template>
  <DialogShell :title="t('dialogs.worktree.title')" :busy="wt.busy" :error="wt.error" @close="wt.close">
    <form id="worktree-form" @submit.prevent="wt.submit">
      <p class="muted">{{ t("dialogs.worktree.explained", { start: wt.label }) }}</p>
      <WorktreeBranchField />
      <WorktreeFolderField />
      <DialogCheck v-model="wt.openAfter" :disabled="wt.busy">{{ t("dialogs.worktree.openAfter") }}</DialogCheck>
      <CommandLine>{{ wt.command }}</CommandLine>
    </form>
    <template #footer>
      <CancelButton :busy="wt.busy" @click="wt.close" />
      <button class="primary" type="submit" form="worktree-form" :disabled="wt.busy || !!wt.problem">
        {{ t("dialogs.worktree.submit") }}
      </button>
    </template>
  </DialogShell>
</template>
