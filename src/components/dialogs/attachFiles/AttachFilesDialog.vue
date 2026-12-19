<script setup lang="ts">
// Box: attach files from this computer to a draft release: the files, what may be wrong with
// them, the upload's progress, and Stop while it runs. The button says so when it replaces some.
import { FilePlus2Icon } from "@lucide/vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import StopButton from "../shared/StopButton.vue";
import { provideAttachFiles } from "./attachFiles";
import ReleaseFilesField from "./ReleaseFilesField.vue";

const props = defineProps<{ request: DialogRequest<"attachFiles"> }>();
const a = provideAttachFiles(props.request);
</script>

<template>
  <DialogShell
    :title="t('dialogs.attachFiles.title', { name: a.release.name })"
    :busy="a.busy"
    :error="a.error"
    :width="37.5"
    @close="a.close"
  >
    <p class="mt-0 mb-13 text-muted">{{ t("dialogs.attachFiles.intro", { tag: a.release.tag }) }}</p>
    <ReleaseFilesField :disabled="a.busy" />
    <template #footer>
      <StopButton v-if="a.busy" @click="a.files.stop" />
      <CancelButton v-else @click="a.close" />
      <Button variant="primary" :disabled="!a.canAttach" @click="a.submit">
        <FilePlus2Icon :size="14" aria-hidden="true" />
        {{ a.files.replaces.length ? t("dialogs.attachFiles.attachReplace") : t("dialogs.attachFiles.attach") }}
      </Button>
    </template>
  </DialogShell>
</template>
