<script setup lang="ts">
// Box: tag a commit: name (suggested as the next version after the newest one, with why a name
// cannot be used), whether it is annotated (with a message, who made it and when; the message
// follows the name until typed in), and pushing it right away.
import { TagIcon } from "@lucide/vue";
import { computed } from "vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import DialogCheck from "../shared/DialogCheck.vue";
import DialogField from "../shared/DialogField.vue";
import DialogInput from "../shared/DialogInput.vue";
import DialogTextarea from "../shared/DialogTextarea.vue";
import FieldHint from "../shared/FieldHint.vue";
import KeptNote from "../shared/KeptNote.vue";
import { provideTag } from "./tag";

const props = defineProps<{ request: DialogRequest<"tag"> }>();
const tag = provideTag(props.request);
const message = computed({ get: () => tag.message, set: (v: string) => tag.editMessage(v) });
</script>

<template>
  <DialogShell :title="t('dialogs.tag.title')" :busy="tag.busy" :error="tag.error" @close="tag.close">
    <form id="tag-form" @submit.prevent="tag.submit">
      <p class="text-muted">{{ t("dialogs.tag.explained", { commit: tag.label }) }}</p>
      <KeptNote v-if="tag.restored" class="mb-8" :busy="tag.busy" @reset="tag.startOver" />
      <DialogField :label="t('dialogs.tag.name')">
        <DialogInput v-model="tag.name" autoselect spellcheck="false" :placeholder="t('dialogs.tag.namePlaceholder')" :disabled="tag.busy" />
        <FieldHint v-if="tag.nameProblem" problem>{{ tag.nameProblem }}</FieldHint>
      </DialogField>
      <div class="flex flex-col gap-5 mb-8">
        <DialogCheck v-model="tag.annotated" :disabled="tag.busy">{{ t("dialogs.tag.annotated") }}</DialogCheck>
        <DialogTextarea v-if="tag.annotated" v-model="message" rows="3" :disabled="tag.busy" :aria-label="t('dialogs.tag.message')" />
      </div>
      <DialogCheck v-if="tag.pushTo" v-model="tag.push" :disabled="tag.busy">
        {{ t("dialogs.tag.push", { remote: tag.pushTo }) }}
      </DialogCheck>
      <CommandLine class="whitespace-pre-line">{{ tag.command }}</CommandLine>
    </form>
    <template #footer>
      <CancelButton :busy="tag.busy" @click="tag.close" />
      <Button variant="primary" type="submit" form="tag-form" :disabled="tag.busy || tag.blocked"><TagIcon :size="14" aria-hidden="true" />{{ t("dialogs.tag.submit") }}</Button>
    </template>
  </DialogShell>
</template>
