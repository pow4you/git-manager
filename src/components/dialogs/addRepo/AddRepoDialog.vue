<script setup lang="ts">
// Box: add a repository that is on this computer already: its path typed or pasted, or picked with
// Browse, which adds it right away. It opens once it is in the list.
import { FolderOpenIcon } from "@lucide/vue";
import { ref } from "vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import { dialogTask } from "../shared/dialogContext";
import FieldHint from "../shared/FieldHint.vue";
import FolderField from "../shared/FolderField.vue";
import { formCheck } from "../shared/formCheck";

const props = defineProps<{ request: DialogRequest<"addRepo"> }>();
const repos = useRepositoriesVM();
const { busy, error, run } = dialogTask();

const folder = ref("");
const { wrong, passes } = formCheck((asked) => ({ folder: asked && !folder.value.trim() && t("common.needed") }));

const close = () => useDialogsStore().close(props.request);
async function submit() {
  if (busy.value || !passes()) return;
  await run(() => repos.addExisting(folder.value, close));
}
</script>

<template>
  <DialogShell :title="t('dialogs.addRepo.title')" :busy="busy" :error="error" :width="32.5" @close="close">
    <form id="add-repo-form" @submit.prevent="submit">
      <FolderField
        v-model="folder"
        :label="t('dialogs.addRepo.folder')"
        :picker-title="t('dialogs.addRepo.title')"
        placeholder="~/code/my-project"
        autofocus
        :disabled="busy"
        :problem="wrong.folder"
        @picked="submit"
      >
        <FieldHint>{{ t("dialogs.addRepo.hint") }}</FieldHint>
      </FolderField>
    </form>
    <template #footer>
      <CancelButton :busy="busy" @click="close" />
      <Button variant="primary" type="submit" form="add-repo-form" :disabled="busy">
        <FolderOpenIcon :size="14" aria-hidden="true" />
        {{ busy ? t("dialogs.addRepo.adding") : t("dialogs.addRepo.add") }}
      </Button>
    </template>
  </DialogShell>
</template>
