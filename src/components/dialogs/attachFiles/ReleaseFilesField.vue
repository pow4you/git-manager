<script setup lang="ts">
// Box: the Files part of a release dialog: the picked files, Add files..., files
// dropped on the window (outlined while they are over it), the SHA256SUMS
// choice, what may be wrong (not built from the tag, names it replaces) and the upload's progress.
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import DialogCheck from "../shared/DialogCheck.vue";
import WarningNote from "../shared/WarningNote.vue";
import { CHECKSUMS, useFilesForm } from "./files";
import PickedFileRow from "./PickedFileRow.vue";
import UploadBar from "./UploadBar.vue";

const props = defineProps<{ disabled?: boolean }>();
const f = useFilesForm();
const over = f.takeDrops(() => props.disabled);
</script>

<template>
  <div class="files-field flex flex-col gap-8 rounded-8" :class="over && 'outline-2 outline-dashed outline-offset-4 outline-accent'">
    <div class="flex items-center justify-between">
      <span class="text-muted">{{ t("dialogs.attachFiles.files") }}</span>
      <Button variant="link" type="button" :disabled="disabled" @click="f.add">{{ t("dialogs.attachFiles.add") }}</Button>
    </div>
    <ul v-if="f.paths.length" class="list m-0 p-0 list-none max-h-[calc(var(--row-height)*6)] overflow-y-auto border border-border rounded-8">
      <PickedFileRow v-for="p in f.paths" :key="p" :path="p" :disabled="disabled" />
    </ul>
    <p v-else class="m-0 text-muted">{{ over ? t("dialogs.attachFiles.drop") : t("dialogs.attachFiles.none") }}</p>
    <DialogCheck v-model="f.checksums" :disabled="disabled">{{ t("dialogs.attachFiles.checksums", { name: CHECKSUMS }) }}</DialogCheck>
    <p v-if="f.problem" class="m-0 text-danger">{{ f.problem }}</p>
    <p v-if="f.twice.length" class="m-0 text-danger">{{ t("dialogs.attachFiles.twice", { names: f.twice.join(", ") }) }}</p>
    <WarningNote v-if="f.warnings.length" class="m-0">
      <p v-for="w in f.warnings" :key="w">{{ w }}</p>
    </WarningNote>
    <p v-if="f.replaces.length" class="text-muted">{{ t("dialogs.attachFiles.replaces", { names: f.replaces.join(", ") }, f.replaces.length) }}</p>
    <UploadBar v-if="f.progress" :progress="f.progress" />
  </div>
</template>
