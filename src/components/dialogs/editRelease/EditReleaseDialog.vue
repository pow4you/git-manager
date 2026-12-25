<script setup lang="ts">
// Box: change the title, notes and pre-release mark of a release that is there already, a draft
// or a published one (which says that everyone sees the change at once).
import { SaveIcon } from "@lucide/vue";
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import CancelButton from "../shared/CancelButton.vue";
import DialogCheck from "../shared/DialogCheck.vue";
import DialogField from "../shared/DialogField.vue";
import DialogInput from "../shared/DialogInput.vue";
import DialogTextarea from "../shared/DialogTextarea.vue";
import KeptNote from "../shared/KeptNote.vue";
import { useEditRelease } from "./editRelease";
import Skeleton from "@/components/ui/Skeleton.vue";

const props = defineProps<{ request: DialogRequest<"editRelease"> }>();
const e = useEditRelease(props.request);
</script>

<template>
  <DialogShell :title="t('dialogs.editRelease.title', { name: e.release.name })" :busy="e.busy" :error="e.error" :width="37.5" @close="e.close">
    <Skeleton v-if="e.loading" :label="t('dialogs.editRelease.loading')" shape="fields" :n="2" />
    <template v-else-if="e.now">
      <p class="mt-0 mb-13 text-muted">{{ t(e.release.draft ? "dialogs.editRelease.draft" : "dialogs.editRelease.published") }}</p>
      <KeptNote v-if="e.restored" :busy="e.busy" @reset="e.startOver" />
      <DialogField :label="t('dialogs.release.name')">
        <DialogInput v-model="e.name" :disabled="e.busy" />
      </DialogField>
      <DialogField :label="t('dialogs.release.notes')">
        <DialogTextarea v-model="e.notes" rows="12" :disabled="e.busy" />
      </DialogField>
      <DialogCheck v-if="e.hasPrerelease" v-model="e.prerelease" :disabled="e.busy">{{ t("dialogs.release.prerelease") }}</DialogCheck>
    </template>
    <template #footer>
      <CancelButton :busy="e.busy" @click="e.close" />
      <Button variant="primary" :disabled="!e.canSave" @click="e.submit">
        <SaveIcon :size="14" aria-hidden="true" />
        {{ t("dialogs.editRelease.save") }}
      </Button>
    </template>
  </DialogShell>
</template>
