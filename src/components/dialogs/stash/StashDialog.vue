<script setup lang="ts">
// Box: stash the uncommitted changes with a message, optionally with untracked files.
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import { provideStash } from "./stash";
import StashMessageField from "./StashMessageField.vue";
import UntrackedCheck from "./UntrackedCheck.vue";

const props = defineProps<{ request: DialogRequest<"stash"> }>();
const stash = provideStash(props.request);
</script>

<template>
  <DialogShell :title="t('dialogs.stash.title')" :busy="stash.busy" :error="stash.error" @close="stash.close">
    <form id="stash-form" @submit.prevent="stash.submit">
      <p class="muted">{{ t("dialogs.stash.explained") }}</p>
      <StashMessageField />
      <UntrackedCheck />
      <CommandLine>{{ stash.command }}</CommandLine>
    </form>
    <template #footer>
      <CancelButton :busy="stash.busy" @click="stash.close" />
      <button class="primary" type="submit" form="stash-form" :disabled="stash.busy">{{ t("dialogs.stash.submit") }}</button>
    </template>
  </DialogShell>
</template>
