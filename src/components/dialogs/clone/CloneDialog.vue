<script setup lang="ts">
// Box: clone a repository: from a GitHub or GitLab account or a URL, into which folder, with options
// for big repositories, then progress; for picked folders, then the folders step.
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import FolderField from "../shared/FolderField.vue";
import StopButton from "../shared/StopButton.vue";
import { provideClone } from "./clone";
import CloneOptions from "./CloneOptions.vue";
import CloneProgressBar from "./CloneProgressBar.vue";
import CloneSubmit from "./CloneSubmit.vue";
import CloneTabs from "./CloneTabs.vue";
import FolderNameField from "./FolderNameField.vue";
import FoldersStep from "./FoldersStep.vue";
import FoldersSubmit from "./FoldersSubmit.vue";
import GithubPicker from "./GithubPicker.vue";
import UrlFields from "./UrlFields.vue";

const props = defineProps<{ request: DialogRequest<"clone"> }>();
const c = provideClone(props.request);
</script>

<template>
  <DialogShell
    :title="c.step === 'folders' ? t('dialogs.clone.folders.title') : t('dialogs.clone.title')"
    :busy="c.busy"
    :error="c.error"
    :width="37.5"
    @close="c.close"
  >
    <form v-if="c.step === 'source'" id="clone-form" @submit.prevent="c.submit">
      <CloneTabs />
      <GithubPicker v-if="c.tab === 'github'" />
      <UrlFields v-else />
      <FolderField
        v-model="c.parent"
        :label="t('dialogs.clone.cloneInto')"
        :picker-title="t('dialogs.clone.pickerTitle')"
        :disabled="c.busy"
      />
      <FolderNameField />
      <CloneOptions />
      <CloneProgressBar v-if="c.progress" :progress="c.progress" />
      <CommandLine v-else-if="c.command">{{ c.command }}</CommandLine>
    </form>
    <FoldersStep v-else />
    <template #note>{{ c.step === "folders" ? t("dialogs.clone.folders.note") : t("dialogs.clone.note") }}</template>
    <template #footer>
      <StopButton v-if="c.busy" @click="c.stop" />
      <CancelButton v-else-if="c.step === 'source'" @click="c.close" />
      <CloneSubmit v-if="c.step === 'source'" />
      <FoldersSubmit v-else />
    </template>
  </DialogShell>
</template>
