<script setup lang="ts">
// Box: a new local repository: git init -b main, optional .gitignore and README, a first commit.
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import DialogCheck from "../shared/DialogCheck.vue";
import FolderField from "../shared/FolderField.vue";
import GitignoreField from "./GitignoreField.vue";
import { provideNewRepo } from "./newRepo";
import ProfileField from "./ProfileField.vue";
import RepoNameField from "./RepoNameField.vue";

const props = defineProps<{ request: DialogRequest<"newRepo"> }>();
const r = provideNewRepo(props.request);
</script>

<template>
  <DialogShell :title="t('dialogs.newRepo.title')" :busy="r.busy" :error="r.error" :width="32.5" @close="r.close">
    <form id="new-repo-form" @submit.prevent="r.submit">
      <FolderField
        v-model="r.parent"
        :label="t('dialogs.newRepo.createIn')"
        :picker-title="t('dialogs.newRepo.pickerTitle')"
        :disabled="r.busy"
      />
      <RepoNameField />
      <GitignoreField />
      <DialogCheck v-model="r.readme" :disabled="r.busy">{{ t("dialogs.newRepo.readme") }}</DialogCheck>
      <ProfileField class="profile" />
      <CommandLine>
        git init -b main{{ r.chosen ? `, profile ${r.chosen.label}` : "" }}{{ r.gitignore ? `, .gitignore (${r.gitignore})` : ""
        }}{{ r.readme ? ", README.md" : "" }}, git commit -m "Initial commit"
      </CommandLine>
    </form>
    <template #note>{{ t("dialogs.newRepo.note") }}</template>
    <template #footer>
      <CancelButton :busy="r.busy" @click="r.close" />
      <button class="primary" type="submit" form="new-repo-form" :disabled="!r.canSubmit">
        {{ r.busy ? t("dialogs.newRepo.creating") : t("dialogs.newRepo.create") }}
      </button>
    </template>
  </DialogShell>
</template>

<style scoped>
.profile {
  margin-top: var(--s8);
}
</style>
