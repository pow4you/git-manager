<script setup lang="ts">
// Box: make a worktree: another folder with its own checked-out branch, sharing this repository.
// Whether it gets a new branch, and its name: a branch that is checked out already (here or in
// another worktree) cannot be checked out twice, so then a new one is needed. The folder is next
// to the repository as `<repo>-<branch>` until edited.
import { FolderGit2Icon } from "@lucide/vue";
import { computed } from "vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import DialogCheck from "../shared/DialogCheck.vue";
import DialogInput from "../shared/DialogInput.vue";
import FieldHint from "../shared/FieldHint.vue";
import FolderField from "../shared/FolderField.vue";
import { provideWorktree } from "./worktree";
import DialogField from "../shared/DialogField.vue";

const props = defineProps<{ request: DialogRequest<"worktree"> }>();
const wt = provideWorktree(props.request);
const folder = computed({ get: () => wt.folder, set: (v: string) => wt.editFolder(v) });
</script>

<template>
  <DialogShell :title="t('dialogs.worktree.title')" :busy="wt.busy" :error="wt.error" @close="wt.close">
    <form id="worktree-form" @submit.prevent="wt.submit">
      <p class="text-muted">{{ t("dialogs.worktree.explained", { start: wt.label }) }}</p>
      <div class="flex flex-col gap-5 mb-8">
        <DialogCheck v-model="wt.newBranch" :disabled="wt.busy || wt.taken">{{ t("dialogs.worktree.newBranch") }}</DialogCheck>
        <DialogField v-if="wt.newBranch" class="mb-0" :problem="wt.wrong.branch">
          <DialogInput
            v-model="wt.branchName"
            autoselect
            spellcheck="false"
            :placeholder="t('dialogs.worktree.branchPlaceholder')"
            :disabled="wt.busy"
            :aria-label="t('dialogs.worktree.newBranch')"
          />
        </DialogField>
        <FieldHint v-if="wt.taken">{{ t("dialogs.worktree.taken", { branch: wt.start }) }}</FieldHint>
        <FieldHint v-else-if="wt.detached && !wt.newBranch">{{ t("dialogs.worktree.detached") }}</FieldHint>
      </div>
      <FolderField v-model="folder" :label="t('dialogs.worktree.folder')" :problem="wt.wrong.folder" :disabled="wt.busy" />
      <DialogCheck v-model="wt.openAfter" :disabled="wt.busy">{{ t("dialogs.worktree.openAfter") }}</DialogCheck>
      <CommandLine>{{ wt.command }}</CommandLine>
    </form>
    <template #footer>
      <CancelButton :busy="wt.busy" @click="wt.close" />
      <Button variant="primary" type="submit" form="worktree-form" :disabled="wt.busy">
        <FolderGit2Icon :size="14" aria-hidden="true" />
        {{ t("dialogs.worktree.submit") }}
      </Button>
    </template>
  </DialogShell>
</template>
