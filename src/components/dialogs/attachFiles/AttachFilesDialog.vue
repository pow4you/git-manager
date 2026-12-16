<script setup lang="ts">
// Box: attach files from this computer to a draft release: the files, what may be wrong with
// them, the upload's progress, and Stop while it runs.
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import StopButton from "../shared/StopButton.vue";
import { provideAttachFiles } from "./attachFiles";
import AttachSubmit from "./AttachSubmit.vue";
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
    <p class="muted intro">{{ t("dialogs.attachFiles.intro", { tag: a.release.tag }) }}</p>
    <ReleaseFilesField :disabled="a.busy" />
    <template #footer>
      <StopButton v-if="a.busy" @click="a.files.stop" />
      <CancelButton v-else @click="a.close" />
      <AttachSubmit :disabled="!a.canAttach" :replaces="a.files.replaces.length > 0" @click="a.submit" />
    </template>
  </DialogShell>
</template>

<style scoped>
.intro {
  margin: 0 0 var(--s13);
}
</style>
