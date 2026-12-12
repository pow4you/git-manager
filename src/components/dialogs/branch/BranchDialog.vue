<script setup lang="ts">
// Box: a new branch, or a new name for one: the name, and for a new branch where it starts, its
// parent and whether to switch to it.
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import { provideBranch } from "./branch";
import BranchNameField from "./BranchNameField.vue";
import BranchSubmit from "./BranchSubmit.vue";
import ParentField from "./ParentField.vue";
import StartField from "./StartField.vue";
import SwitchCheck from "./SwitchCheck.vue";

const props = defineProps<{ request: DialogRequest<"branch"> }>();
const b = provideBranch(props.request);
</script>

<template>
  <DialogShell
    :title="b.mode === 'rename' ? t('dialogs.branch.titleRename', { branch: b.from }) : t('dialogs.branch.titleNew')"
    :busy="b.busy"
    :error="b.error"
    @close="b.close"
  >
    <form id="branch-form" @submit.prevent="b.submit">
      <BranchNameField />
      <template v-if="b.mode === 'create'">
        <StartField />
        <ParentField />
        <SwitchCheck />
      </template>
      <CommandLine>{{ b.command }}</CommandLine>
    </form>
    <template #note>{{ t("common.undoNote") }}</template>
    <template #footer>
      <CancelButton :busy="b.busy" @click="b.close" />
      <BranchSubmit />
    </template>
  </DialogShell>
</template>
