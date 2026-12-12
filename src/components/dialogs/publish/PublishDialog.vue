<script setup lang="ts">
// Box: publish a local repository: create it on GitHub, add it as a remote, push the current
// branch. The form first, then the confirmation.
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import PublishConfirm from "./PublishConfirm.vue";
import PublishFields from "./PublishFields.vue";
import { providePublish } from "./publish";
import PublishSubmit from "./PublishSubmit.vue";

const props = defineProps<{ request: DialogRequest<"publish"> }>();
const p = providePublish(props.request);
</script>

<template>
  <DialogShell :title="t('dialogs.publish.title')" :busy="p.busy" :error="p.error" :width="32.5" @close="p.close">
    <form id="publish-form" @submit.prevent="p.submit">
      <PublishFields v-if="!p.confirming" />
      <PublishConfirm v-else />
      <CommandLine v-if="p.info">
        POST {{ p.owner === p.account ? "/user/repos" : `/orgs/${p.owner}/repos` }}, git remote add {{ p.info.remote }}, git
        config --local credential.https://github.com.username {{ p.account }}, git push --set-upstream {{ p.info.remote }}
        {{ p.info.branch }}
      </CommandLine>
    </form>
    <template #footer>
      <button v-if="p.confirming" type="button" :disabled="p.busy" @click="p.confirming = false">
        {{ t("dialogs.publish.back") }}
      </button>
      <CancelButton v-else :busy="p.busy" @click="p.close" />
      <PublishSubmit />
    </template>
  </DialogShell>
</template>
