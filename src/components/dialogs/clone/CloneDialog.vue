<script setup lang="ts">
// Box: clone a repository: from a GitHub or GitLab account or a URL, into which folder, then progress.
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import FolderField from "../shared/FolderField.vue";
import { provideClone } from "./clone";
import CloneProgressBar from "./CloneProgressBar.vue";
import CloneSubmit from "./CloneSubmit.vue";
import CloneTabs from "./CloneTabs.vue";
import FolderNameField from "./FolderNameField.vue";
import GithubPicker from "./GithubPicker.vue";
import UrlFields from "./UrlFields.vue";

const props = defineProps<{ request: DialogRequest<"clone"> }>();
const c = provideClone(props.request);
</script>

<template>
  <DialogShell :title="t('dialogs.clone.title')" :busy="c.busy" :error="c.error" :width="37.5" @close="c.close">
    <form id="clone-form" @submit.prevent="c.submit">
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
      <CloneProgressBar v-if="c.progress" />
      <CommandLine v-else-if="c.source">git clone --progress {{ c.source.url }} {{ c.folder.trim() }}</CommandLine>
    </form>
    <template #note>{{ t("dialogs.clone.note") }}</template>
    <template #footer>
      <CancelButton :busy="c.busy" @click="c.close" />
      <CloneSubmit />
    </template>
  </DialogShell>
</template>
