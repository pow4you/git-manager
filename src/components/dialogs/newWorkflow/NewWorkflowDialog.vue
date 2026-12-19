<script setup lang="ts">
// Box: a new GitHub workflow file from a starter (runs on push, pull requests and by hand),
// named after the workflow, then opened in the IDE.
import { FilePlusIcon } from "@lucide/vue";
import { computed, ref } from "vue";
import { api } from "@/api";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import { useDialogsStore } from "@/stores/dialogs";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import { dialogTask } from "../shared/dialogContext";
import DialogField from "../shared/DialogField.vue";
import DialogInput from "../shared/DialogInput.vue";
import FieldHint from "../shared/FieldHint.vue";

const props = defineProps<{ request: DialogRequest<"newWorkflow"> }>();
const dialogs = useDialogsStore();
const repos = useReposStore();
const { busy, error, run } = dialogTask();

const name = ref("CI");
/** The file name the backend gives it (forge/pipelines.rs `file_name`). */
const file = computed(() => {
  const slug = name.value.trim().toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "");
  return slug ? `.github/workflows/${slug}.yml` : null;
});

const close = () => dialogs.close(props.request);
async function submit() {
  const current = repos.current;
  if (busy.value || !current || !file.value) return;
  await run(async () => {
    const rel = await api.createWorkflow(current.path, name.value.trim());
    close();
    useNoticesStore().say(t("dialogs.newWorkflow.created", { file: rel }));
    void useRepoStore().refresh();
    await api.openInIde(current.path, rel).catch((e) => useNoticesStore().fail(e));
  });
}
</script>

<template>
  <DialogShell :title="t('dialogs.newWorkflow.title')" :busy="busy" :error="error" @close="close">
    <form id="new-workflow-form" @submit.prevent="submit">
      <p class="text-muted">{{ t("dialogs.newWorkflow.explained") }}</p>
      <DialogField :label="t('dialogs.newWorkflow.name')">
        <DialogInput v-model="name" autoselect spellcheck="false" :disabled="busy" />
        <FieldHint>{{ file ? t("dialogs.newWorkflow.file", { file }) : t("dialogs.newWorkflow.noName") }}</FieldHint>
      </DialogField>
    </form>
    <template #footer>
      <CancelButton :busy="busy" @click="close" />
      <Button variant="primary" type="submit" form="new-workflow-form" :disabled="busy || !file"><FilePlusIcon :size="14" aria-hidden="true" />{{ t("dialogs.newWorkflow.submit") }}</Button>
    </template>
  </DialogShell>
</template>
