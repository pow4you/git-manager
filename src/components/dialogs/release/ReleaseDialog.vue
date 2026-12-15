<script setup lang="ts">
// Box: make a release from a tag: its title, notes drafted from the commits since the tag before
// it, pre-release, and files to attach. GitHub saves it as a draft (then sends the files) to
// publish later; GitLab publishes, after asking.
import { t } from "@/i18n";
import type { DialogRequest } from "@/stores/dialogs";
import DialogShell from "@/components/ui/dialog/DialogShell.vue";
import ReleaseFilesField from "../attachFiles/ReleaseFilesField.vue";
import CancelButton from "../shared/CancelButton.vue";
import DialogCheck from "../shared/DialogCheck.vue";
import DialogField from "../shared/DialogField.vue";
import DialogInput from "../shared/DialogInput.vue";
import DialogTextarea from "../shared/DialogTextarea.vue";
import StopButton from "../shared/StopButton.vue";
import { provideRelease } from "./release";
import ReleaseStatus from "./ReleaseStatus.vue";
import ReleaseTagLine from "./ReleaseTagLine.vue";

const props = defineProps<{ request: DialogRequest<"release"> }>();
const rel = provideRelease(props.request);
</script>

<template>
  <DialogShell
    :title="t('dialogs.release.title')"
    :label="t('dialogs.release.title')"
    :busy="rel.busy"
    :error="rel.error"
    :width="37.5"
    @close="rel.close"
  >
    <template #head><ReleaseTagLine /></template>
    <p v-if="!rel.choices.length" class="muted">{{ t("dialogs.release.noTags") }}</p>
    <ReleaseStatus />
    <template v-if="!rel.loading && rel.draft && !rel.hasRelease">
      <DialogField class="spaced" :label="t('dialogs.release.name')">
        <DialogInput v-model="rel.name" :disabled="rel.busy" />
      </DialogField>
      <DialogField class="spaced" :label="t('dialogs.release.notes')">
        <DialogTextarea v-model="rel.notes" rows="8" :disabled="rel.busy" @input="rel.touched = true" />
      </DialogField>
      <DialogCheck v-if="rel.drafts" v-model="rel.prerelease" class="spaced" :disabled="rel.busy">
        {{ t("dialogs.release.prerelease") }}
      </DialogCheck>
      <ReleaseFilesField v-if="rel.drafts" class="spaced" :disabled="rel.busy" />
    </template>
    <template #footer>
      <StopButton v-if="rel.files.progress" @click="rel.files.stop" />
      <CancelButton v-else :busy="rel.busy" @click="rel.close" />
      <button class="primary" :disabled="!rel.canCreate" @click="rel.submit">
        {{ rel.drafts ? t("dialogs.release.saveDraft") : t("dialogs.release.publishEllipsis") }}
      </button>
    </template>
  </DialogShell>
</template>

<style scoped>
.spaced {
  margin: var(--s8) 0 0;
}
</style>
