<script setup lang="ts">
// Box: run a command on a commit: the command, what it prints, how it ended (with the test files
// that failed), and Run, or Stop while it runs. Its folder can be deleted from here.
import { CheckIcon, PlayIcon, Trash2Icon } from "@lucide/vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import DialogField from "../shared/DialogField.vue";
import DialogInput from "../shared/DialogInput.vue";
import FieldHint from "../shared/FieldHint.vue";
import StopButton from "../shared/StopButton.vue";
import RunOutput from "../shared/RunOutput.vue";
import { useRunCommand } from "./runCommand";

const props = defineProps<{ request: DialogRequest<"runCommand"> }>();
const r = useRunCommand(props.request);
</script>

<template>
  <DialogShell :title="t('dialogs.runCommand.title', { commit: request.label })" :busy="r.busy" :error="r.error" :width="42.5" @close="r.close">
    <template #head><p class="text-muted">{{ t("dialogs.runCommand.explained") }}</p></template>
    <DialogField :label="t('dialogs.runCommand.command')" :problem="r.wrong.command">
      <DialogInput v-model="r.command" class="font-mono" autofocus :disabled="r.busy" :placeholder="t('dialogs.runCommand.placeholder')" @keydown.enter="r.run" />
      <FieldHint>{{ t("dialogs.runCommand.testHint", { test: "{test}" }) }}</FieldHint>
    </DialogField>
    <RunOutput v-if="r.running || r.output" :text="r.output" />
    <div role="status">
      <p v-if="r.running" class="text-muted">{{ r.status }}</p>
      <p v-else-if="r.stopped" class="text-muted">{{ t("dialogs.runCommand.stopped") }}</p>
      <template v-else-if="r.outcome">
        <p class="font-semibold" :class="r.outcome.passed ? 'text-ok' : 'text-danger'">{{ r.result }}</p>
        <p v-if="r.outcome.failed.length" class="text-danger [overflow-wrap:anywhere]">{{ t("dialogs.runCommand.failedTests", { files: r.outcome.failed.join(", ") }) }}</p>
        <p v-if="r.outcome.covered" class="text-muted">{{ t("dialogs.runCommand.covered", r.outcome.covered) }}</p>
      </template>
    </div>
    <template #note>{{ t("dialogs.runCommand.note") }}</template>
    <template #footer>
      <Button :disabled="r.busy" :title="t('dialogs.runCommand.deleteTitle')" @click="r.deleteFolder"><Trash2Icon :size="14" aria-hidden="true" />{{ t("dialogs.runCommand.delete") }}</Button>
      <Button :disabled="r.busy" @click="r.close"><CheckIcon :size="14" aria-hidden="true" />{{ t("common.done") }}</Button>
      <StopButton v-if="r.running" @click="r.stop" />
      <Button v-else variant="primary" :disabled="!r.canRun" @click="r.run"><PlayIcon :size="14" aria-hidden="true" />{{ t("dialogs.runCommand.run") }}</Button>
    </template>
  </DialogShell>
</template>
