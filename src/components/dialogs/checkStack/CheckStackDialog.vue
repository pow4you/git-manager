<script setup lang="ts">
// Box: check a stack: the command, how many commits at once, whether to run it again where it ran
// before, every commit of the stack with how it went, the output of the one looked at, and Check,
// or Stop while it runs.
import { CheckIcon, PlayIcon } from "@lucide/vue";
import { shortSha } from "@/format";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import Select from "@/components/ui/Select.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import StatusDot from "@/components/ui/StatusDot.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import DialogCheck from "../shared/DialogCheck.vue";
import DialogField from "../shared/DialogField.vue";
import DialogInput from "../shared/DialogInput.vue";
import RunOutput from "../shared/RunOutput.vue";
import StopButton from "../shared/StopButton.vue";
import { useCheckStack } from "./checkStack";
import Skeleton from "@/components/ui/Skeleton.vue";

const props = defineProps<{ request: DialogRequest<"checkStack"> }>();
const c = useCheckStack(props.request);

const DOTS: Record<string, string> = { passed: "success", failed: "failure", running: "running" };
</script>

<template>
  <DialogShell :title="t('dialogs.checkStack.title', { branch: request.branch })" :busy="c.running" :error="c.error" :width="42.5" @close="c.close">
    <template #head><p class="text-muted">{{ t("dialogs.checkStack.explained") }}</p></template>
    <DialogField :label="t('dialogs.runCommand.command')" :problem="c.wrong.command">
      <DialogInput v-model="c.command" class="font-mono" autofocus :disabled="c.running" :placeholder="t('dialogs.runCommand.placeholder')" @keydown.enter="c.run" />
    </DialogField>
    <div class="flex flex-wrap items-center gap-x-13 gap-y-5 mb-8">
      <label class="flex items-center gap-5">
        {{ t("dialogs.checkStack.atOnce") }}
        <Select v-model="c.atOnce" :disabled="c.running">
          <SelectOption v-for="n in ['1', '2', '3', '4']" :key="n" :value="n">{{ n }}</SelectOption>
        </Select>
      </label>
      <DialogCheck v-model="c.again" :disabled="c.running">{{ t("dialogs.checkStack.again") }}</DialogCheck>
    </div>
    <Skeleton v-if="c.loading" class="mb-8" :label="t('dialogs.checkStack.reading')" shape="list" :n="4" />
    <p v-else-if="!c.commits.length && !c.error" class="text-muted">{{ t("dialogs.checkStack.none") }}</p>
    <ol v-else class="list-none m-0 mb-8 py-3 px-3 max-h-[13rem] overflow-auto border border-border rounded-8">
      <li v-for="(x, i) in c.commits" :key="x.hash">
        <p v-if="x.branch !== c.commits[i - 1]?.branch" class="mt-3 mx-5 mb-2 text-12 font-semibold text-muted truncate">{{ x.branch }}</p>
        <Button
          variant="quiet"
          class="w-full justify-start gap-8 py-2 px-5 font-normal"
          :class="[c.stateOf(x.hash), c.looking === x.hash && 'bg-bg-selected']"
          :aria-pressed="c.looking === x.hash"
          @click="c.pick(x.hash)"
        >
          <StatusDot :state="DOTS[c.stateOf(x.hash)] ?? 'none'" />
          <span class="font-mono text-12 text-muted">{{ shortSha(x.hash) }}</span>
          <span class="flex-1 min-w-0 truncate text-left">{{ x.subject }}</span>
          <span class="text-12 text-muted">{{ t(`dialogs.checkStack.${c.stateOf(x.hash)}`) }}</span>
        </Button>
      </li>
    </ol>
    <template v-if="c.text">
      <p class="mb-3 text-12 text-muted truncate">{{ c.lookingAt }}</p>
      <RunOutput :text="c.text" />
    </template>
    <p v-if="c.commits.length" role="status" class="mb-0">{{ c.stopped ? t("dialogs.runCommand.stopped") : "" }} {{ c.summary }}</p>
    <template #note>{{ t("dialogs.checkStack.note") }}</template>
    <template #footer>
      <Button :disabled="c.running" @click="c.close"><CheckIcon :size="14" aria-hidden="true" />{{ t("common.done") }}</Button>
      <StopButton v-if="c.running" @click="c.stop" />
      <Button v-else variant="primary" :disabled="!c.canRun" @click="c.run"><PlayIcon :size="14" aria-hidden="true" />{{ t("dialogs.checkStack.check") }}</Button>
    </template>
  </DialogShell>
</template>
