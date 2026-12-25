<script setup lang="ts">
// Box: a new GitHub workflow file from a starter (runs on push, pull requests and by hand),
// named after the workflow, then opened in the IDE.
import { FilePlusIcon } from "@lucide/vue";
import { computed, ref } from "vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useForgeVM } from "@/viewmodels/forge";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import { dialogTask } from "../shared/dialogContext";
import DialogField from "../shared/DialogField.vue";
import DialogInput from "../shared/DialogInput.vue";
import FieldHint from "../shared/FieldHint.vue";
import { formCheck } from "../shared/formCheck";

const props = defineProps<{ request: DialogRequest<"newWorkflow"> }>();
const dialogs = useDialogsStore();
const forge = useForgeVM();
const { busy, error, run } = dialogTask();

const name = ref("CI");
/** The file name the backend gives it (forge/pipelines.rs `file_name`). */
const file = computed(() => {
  const slug = name.value.trim().toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "");
  return slug ? `.github/workflows/${slug}.yml` : null;
});

const { wrong, passes } = formCheck((asked) => ({ name: asked && !file.value && t("dialogs.newWorkflow.noName") }));

const close = () => dialogs.close(props.request);
async function submit() {
  if (busy.value || !passes()) return;
  await run(() => forge.createWorkflow(name.value.trim(), close));
}
</script>

<template>
  <DialogShell :title="t('dialogs.newWorkflow.title')" :busy="busy" :error="error" @close="close">
    <form id="new-workflow-form" @submit.prevent="submit">
      <p class="text-muted">{{ t("dialogs.newWorkflow.explained") }}</p>
      <DialogField :label="t('dialogs.newWorkflow.name')" :problem="wrong.name">
        <DialogInput v-model="name" autoselect spellcheck="false" :disabled="busy" />
        <FieldHint v-if="!wrong.name">{{ file ? t("dialogs.newWorkflow.file", { file }) : t("dialogs.newWorkflow.noName") }}</FieldHint>
      </DialogField>
    </form>
    <template #footer>
      <CancelButton :busy="busy" @click="close" />
      <Button variant="primary" type="submit" form="new-workflow-form" :disabled="busy"><FilePlusIcon :size="14" aria-hidden="true" />{{ t("dialogs.newWorkflow.submit") }}</Button>
    </template>
  </DialogShell>
</template>
