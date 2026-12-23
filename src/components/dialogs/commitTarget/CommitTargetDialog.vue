<script setup lang="ts">
// Box: move or copy one commit to another local branch.
import { ArrowRightLeftIcon, CopyPlusIcon } from "@lucide/vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import ConflictFiles from "../shared/ConflictFiles.vue";
import DialogCheck from "../shared/DialogCheck.vue";
import FieldHint from "../shared/FieldHint.vue";
import WarningNote from "../shared/WarningNote.vue";
import { provideCommitTarget } from "./commitTarget";
import TargetField from "./TargetField.vue";

const props = defineProps<{ request: DialogRequest<"commitTarget"> }>();
const c = provideCommitTarget(props.request);
</script>

<template>
  <DialogShell
    :title="t(c.mode === 'move' ? 'dialogs.commitTarget.titleMove' : 'dialogs.commitTarget.titleCopy', { hash: c.short })"
    :busy="c.busy"
    :error="c.error"
    @close="c.close"
  >
    <p class="text-muted">{{ c.subject }}</p>
    <TargetField v-if="c.targets.length" />
    <WarningNote v-else>{{ t("dialogs.commitTarget.noOtherBranch") }}</WarningNote>
    <p v-if="c.target">{{ c.explanation }}</p>
    <div v-if="c.mode === 'copy' && c.target" class="flex flex-wrap items-center gap-x-8 mb-8">
      <DialogCheck v-model="c.sameChange" :disabled="c.busy">{{ t("dialogs.commitTarget.sameChange") }}</DialogCheck>
      <FieldHint>{{ t(c.sameChange ? "dialogs.commitTarget.keepsId" : "dialogs.commitTarget.forksId") }}</FieldHint>
    </div>
    <ConflictFiles v-if="c.conflicts?.files.length" :message="c.conflicts.message" :files="c.conflicts.files" />
    <WarningNote v-else-if="c.conflicts">{{ c.conflicts.message }}</WarningNote>
    <CommandLine v-if="c.target">{{ c.command }}</CommandLine>
    <template #note>{{ t("common.undoNote") }}</template>
    <template #footer>
      <CancelButton :busy="c.busy" @click="c.close" />
      <Button variant="primary" :disabled="c.busy || c.checking || !c.target || c.conflicts?.refuses" @click="c.submit">
        <component :is="c.mode === 'move' ? ArrowRightLeftIcon : CopyPlusIcon" :size="14" aria-hidden="true" />
        {{
          c.busy
            ? t("common.working")
            : t(c.mode === "move" ? "dialogs.commitTarget.moveTo" : "dialogs.commitTarget.copyTo", { target: c.target })
        }}
      </Button>
    </template>
  </DialogShell>
</template>
