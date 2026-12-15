<script setup lang="ts">
// Box: the Files part of a release dialog: the picked files, Add files..., the SHA256SUMS
// choice, what may be wrong (not built from the tag, names it replaces) and the upload's progress.
import { t } from "@/i18n";
import DialogCheck from "../shared/DialogCheck.vue";
import WarningNote from "../shared/WarningNote.vue";
import { CHECKSUMS, useFilesForm } from "./files";
import PickedFileRow from "./PickedFileRow.vue";
import UploadBar from "./UploadBar.vue";

defineProps<{ disabled?: boolean }>();
const f = useFilesForm();
</script>

<template>
  <div class="files-field">
    <div class="head">
      <span class="muted">{{ t("dialogs.attachFiles.files") }}</span>
      <button type="button" class="link" :disabled="disabled" @click="f.add">{{ t("dialogs.attachFiles.add") }}</button>
    </div>
    <ul v-if="f.paths.length" class="list">
      <PickedFileRow v-for="p in f.paths" :key="p" :path="p" :disabled="disabled" />
    </ul>
    <p v-else class="muted empty">{{ t("dialogs.attachFiles.none") }}</p>
    <DialogCheck v-model="f.checksums" :disabled="disabled">{{ t("dialogs.attachFiles.checksums", { name: CHECKSUMS }) }}</DialogCheck>
    <p v-if="f.problem" class="error">{{ f.problem }}</p>
    <p v-if="f.twice.length" class="error">{{ t("dialogs.attachFiles.twice", { names: f.twice.join(", ") }) }}</p>
    <WarningNote v-if="f.warnings.length" class="note">
      <p v-for="w in f.warnings" :key="w">{{ w }}</p>
    </WarningNote>
    <p v-if="f.replaces.length" class="muted">{{ t("dialogs.attachFiles.replaces", { names: f.replaces.join(", ") }, f.replaces.length) }}</p>
    <UploadBar v-if="f.progress" :progress="f.progress" />
  </div>
</template>

<style scoped>
.files-field {
  display: flex;
  flex-direction: column;
  gap: var(--s8);
}

.head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.list {
  margin: 0;
  padding: 0;
  list-style: none;
  max-height: calc(var(--row-height) * 6);
  overflow-y: auto;
  border: 1px solid var(--border);
  border-radius: var(--radius);
}

.empty,
.error,
.note {
  margin: 0;
}

.error {
  color: var(--danger);
}
</style>
