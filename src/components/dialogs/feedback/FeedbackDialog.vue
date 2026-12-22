<script setup lang="ts">
// Box: send feedback: the kind (bug, idea, crash), a title and description, what to attach
// (versions, this session's errors, earlier crashes, the end of the log), a preview of exactly
// what is sent, and who sends it (a github.com account, or the browser).
import { SendIcon } from "@lucide/vue";
import { t } from "@/i18n";
import type { ReportKind } from "@/feedback";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import SelectOption from "@/components/ui/SelectOption.vue";
import CancelButton from "../shared/CancelButton.vue";
import DialogCheck from "../shared/DialogCheck.vue";
import DialogField from "../shared/DialogField.vue";
import DialogInput from "../shared/DialogInput.vue";
import DialogSelect from "../shared/DialogSelect.vue";
import DialogTextarea from "../shared/DialogTextarea.vue";
import FieldHint from "../shared/FieldHint.vue";
import KeptNote from "../shared/KeptNote.vue";
import { LOG_LINES, provideFeedback } from "./feedback";

const props = defineProps<{ request: DialogRequest<"feedback"> }>();
const f = provideFeedback(props.request);
</script>

<template>
  <DialogShell :title="t('dialogs.feedback.title')" :busy="f.busy" :error="f.error" :width="37.5" @close="f.close">
    <form id="feedback-form" @submit.prevent="f.submit">
      <div class="flex gap-5 mb-8" role="tablist">
        <Button
          v-for="k in (f.crashCount ? ['bug', 'idea', 'crash'] : ['bug', 'idea']) as ReportKind[]"
          :key="k"
          variant="tab"
          type="button"
          role="tab"
          :active="f.kind === k"
          :aria-selected="f.kind === k"
          :disabled="f.busy"
          @click="f.kind = k"
        >
          {{ t(`dialogs.feedback.kinds.${k}`) }}
        </Button>
      </div>
      <KeptNote v-if="f.restored" class="mb-8" :busy="f.busy" @reset="f.startOver" />
      <DialogField :label="t('dialogs.feedback.titleLabel')">
        <DialogInput v-model="f.title" autoselect :placeholder="t(`dialogs.feedback.titlePlaceholder.${f.kind as ReportKind}`)" :disabled="f.busy" />
      </DialogField>
      <DialogField :label="t('dialogs.feedback.description')">
        <DialogTextarea v-model="f.description" rows="5" :placeholder="t(`dialogs.feedback.descriptionPlaceholder.${f.kind as ReportKind}`)" :disabled="f.busy" />
      </DialogField>
      <div class="flex flex-col gap-5 mb-8">
        <span class="text-muted">{{ t("dialogs.feedback.attach") }}</span>
        <DialogCheck v-model="f.includeSystem" :disabled="f.busy">{{ t("dialogs.feedback.includeSystem") }}</DialogCheck>
        <DialogCheck v-model="f.includeErrors" :disabled="f.busy || !f.errorCount">
          {{ t("dialogs.feedback.includeErrors", f.errorCount) }}
        </DialogCheck>
        <DialogCheck v-if="f.crashCount" v-model="f.includeCrashes" :disabled="f.busy">
          {{ t("dialogs.feedback.includeCrashes", f.crashCount) }}
        </DialogCheck>
        <DialogCheck v-model="f.includeLog" :disabled="f.busy">{{ t("dialogs.feedback.includeLog", { lines: LOG_LINES }) }}</DialogCheck>
        <FieldHint>{{ t("dialogs.feedback.privacy") }}</FieldHint>
      </div>
      <details class="mb-8">
        <summary class="cursor-pointer text-muted">{{ t("dialogs.feedback.preview") }}</summary>
        <pre class="mt-5 mb-0 p-8 max-h-[13rem] overflow-auto rounded-8 bg-bg-subtle border border-border font-mono text-12 whitespace-pre-wrap break-words select-text">{{ f.fullTitle }}

{{ f.body }}</pre>
      </details>
      <FieldHint v-if="f.tooLong" problem class="block mb-8">{{ t("dialogs.feedback.tooLong") }}</FieldHint>
      <DialogField :label="t('dialogs.feedback.sendAs')" class="mb-0">
        <DialogSelect v-model="f.sendAs" :disabled="f.busy">
          <SelectOption v-for="a in f.accounts" :key="a" :value="a">{{ a }}</SelectOption>
          <SelectOption value="">{{ t("dialogs.feedback.inBrowser") }}</SelectOption>
        </DialogSelect>
        <FieldHint>{{ t(f.sendAs ? "dialogs.feedback.publicAccount" : "dialogs.feedback.publicBrowser") }}</FieldHint>
      </DialogField>
    </form>
    <template #footer>
      <CancelButton :busy="f.busy" @click="f.close" />
      <Button variant="primary" type="submit" form="feedback-form" :disabled="f.busy || f.blocked">
        <SendIcon :size="14" aria-hidden="true" />
        {{ t(f.sendAs ? "dialogs.feedback.submit" : "dialogs.feedback.submitBrowser") }}
      </Button>
    </template>
  </DialogShell>
</template>
