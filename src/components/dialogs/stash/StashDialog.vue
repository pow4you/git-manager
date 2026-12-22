<script setup lang="ts">
// Box: stash the uncommitted changes with a message (empty takes git's default, named after the
// branch), optionally with untracked files (only when there are any).
import { ArchiveIcon } from "@lucide/vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import CommandLine from "../shared/CommandLine.vue";
import DialogCheck from "../shared/DialogCheck.vue";
import DialogField from "../shared/DialogField.vue";
import DialogInput from "../shared/DialogInput.vue";
import KeptNote from "../shared/KeptNote.vue";
import { provideStash } from "./stash";

const props = defineProps<{ request: DialogRequest<"stash"> }>();
const stash = provideStash(props.request);
</script>

<template>
  <DialogShell :title="t('dialogs.stash.title')" :busy="stash.busy" :error="stash.error" @close="stash.close">
    <form id="stash-form" @submit.prevent="stash.submit">
      <p class="text-muted">{{ t("dialogs.stash.explained") }}</p>
      <KeptNote v-if="stash.restored" class="mb-8" :busy="stash.busy" @reset="stash.startOver" />
      <DialogField :label="t('dialogs.stash.message')">
        <DialogInput
          v-model="stash.message"
          autofocus
          :placeholder="stash.branch ? t('dialogs.stash.placeholderBranch', { branch: stash.branch }) : t('dialogs.stash.placeholder')"
          :disabled="stash.busy"
        />
      </DialogField>
      <DialogCheck v-model="stash.untracked" :disabled="stash.busy || !stash.hasUntracked">{{ t("dialogs.stash.untracked") }}</DialogCheck>
      <CommandLine>{{ stash.command }}</CommandLine>
    </form>
    <template #footer>
      <CancelButton :busy="stash.busy" @click="stash.close" />
      <Button variant="primary" type="submit" form="stash-form" :disabled="stash.busy"><ArchiveIcon :size="14" aria-hidden="true" />{{ t("dialogs.stash.submit") }}</Button>
    </template>
  </DialogShell>
</template>
