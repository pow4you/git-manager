<script setup lang="ts">
// Box: find the first bad commit: a good and a bad commit and who marks the ones between (a
// command, or the user), then the commit that is up with Good, Bad and Skip, and at the end the
// first bad commit, which History shows too.
import { CheckIcon, FolderOpenIcon, SearchCodeIcon, Undo2Icon, XIcon } from "@lucide/vue";
import { shortSha } from "@/format";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import ChoiceLabel from "../shared/ChoiceLabel.vue";
import CommitList from "../shared/CommitList.vue";
import DialogField from "../shared/DialogField.vue";
import DialogInput from "../shared/DialogInput.vue";
import RunOutput from "../shared/RunOutput.vue";
import StopButton from "../shared/StopButton.vue";
import { useBisect } from "./bisect";

const props = defineProps<{ request: DialogRequest<"bisect"> }>();
const b = useBisect(props.request);
</script>

<template>
  <DialogShell :title="t('dialogs.bisect.title')" :busy="b.running" :error="b.error" :width="40" @close="b.close">
    <template #head><p class="text-muted">{{ t("dialogs.bisect.explained") }}</p></template>
    <template v-if="!b.step">
      <div class="flex gap-13">
        <DialogField class="flex-1 min-w-0" :label="t('dialogs.bisect.good')" :problem="b.wrong.good">
          <DialogInput v-model="b.good" class="font-mono min-w-0" :autofocus="!b.good" :disabled="b.running" :placeholder="t('dialogs.bisect.placeholder')" />
        </DialogField>
        <DialogField class="flex-1 min-w-0" :label="t('dialogs.bisect.bad')" :problem="b.wrong.bad">
          <DialogInput v-model="b.bad" class="font-mono min-w-0" :disabled="b.running" />
        </DialogField>
      </div>
      <div class="flex flex-wrap gap-x-13 gap-y-5 mb-8">
        <ChoiceLabel><input v-model="b.by" type="radio" value="command" :disabled="b.running" /> {{ t("dialogs.bisect.byCommand") }}</ChoiceLabel>
        <ChoiceLabel><input v-model="b.by" type="radio" value="hand" :disabled="b.running" /> {{ t("dialogs.bisect.byHand") }}</ChoiceLabel>
      </div>
      <DialogField v-if="b.by === 'command'" :label="t('dialogs.runCommand.command')" :problem="b.wrong.command">
        <DialogInput v-model="b.command" class="font-mono" :disabled="b.running" :placeholder="t('dialogs.runCommand.placeholder')" @keydown.enter="b.begin" />
      </DialogField>
      <RunOutput v-if="b.running || b.output" :text="b.output" />
      <p v-if="b.running || b.stopped" role="status" class="mb-0 text-muted">{{ b.running ? b.status : t("dialogs.runCommand.stopped") }}</p>
    </template>
    <div v-else role="status">
      <template v-if="b.step.found">
        <p>{{ t("dialogs.bisect.found") }}</p>
        <CommitList :commits="[b.step.found]" />
      </template>
      <template v-else-if="b.step.next">
        <p>{{ t("dialogs.bisect.try", { left: b.step.left }, b.step.steps) }}</p>
        <CommitList class="mb-8" :commits="[b.step.next]" />
        <div class="flex flex-wrap gap-8">
          <Button :disabled="b.busy" @click="b.mark('good')"><CheckIcon :size="14" class="text-ok" aria-hidden="true" />{{ t("dialogs.bisect.isGood") }}</Button>
          <Button :disabled="b.busy" @click="b.mark('bad')"><XIcon :size="14" class="text-danger" aria-hidden="true" />{{ t("dialogs.bisect.isBad") }}</Button>
          <Button :disabled="b.busy" :title="t('dialogs.bisect.skipTitle')" @click="b.mark('skip')">{{ t("dialogs.bisect.skip") }}</Button>
          <Button :disabled="b.busy" :title="t('dialogs.bisect.filesTitle')" @click="b.openFiles"><FolderOpenIcon :size="14" aria-hidden="true" />{{ t("dialogs.bisect.files") }}</Button>
          <Button v-if="b.earlier.length" :disabled="b.busy" @click="b.back"><Undo2Icon :size="14" aria-hidden="true" />{{ t("dialogs.bisect.back") }}</Button>
        </div>
      </template>
      <template v-else>
        <p>{{ t("dialogs.bisect.open") }}</p>
        <CommitList :commits="b.step.suspects" :total="b.step.left" />
      </template>
      <p class="mt-8 mb-0 text-12 text-muted">
        {{ t("dialogs.bisect.marks", { good: b.step.good.map(shortSha).join(", "), bad: shortSha(b.step.bad) }) }}
      </p>
    </div>
    <template #note>{{ b.step && !b.step.found ? t("dialogs.bisect.kept") : "" }}</template>
    <template #footer>
      <Button v-if="b.step" :disabled="b.busy" @click="b.startOver">{{ t("dialogs.bisect.startOver") }}</Button>
      <Button :variant="b.step?.found ? 'primary' : undefined" :disabled="b.running" @click="b.close">{{ t("common.done") }}</Button>
      <StopButton v-if="b.running" @click="b.stop" />
      <Button v-else-if="!b.step" variant="primary" :disabled="!b.canBegin" @click="b.begin"><SearchCodeIcon :size="14" aria-hidden="true" />{{ t("dialogs.bisect.begin") }}</Button>
    </template>
  </DialogShell>
</template>
