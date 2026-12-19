<script setup lang="ts">
// Box: a folder path with Browse, which opens the system folder picker; `problem` marks the field
// red and says what is wrong under it.
import { FolderOpenIcon } from "@lucide/vue";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import DialogField from "./DialogField.vue";
import DialogInput from "./DialogInput.vue";
import FieldHint from "./FieldHint.vue";

const props = defineProps<{ label: string; disabled?: boolean; pickerTitle?: string; problem?: string | null }>();
const model = defineModel<string>({ required: true });

async function browse() {
  const folder = await openDialog({ directory: true, title: props.pickerTitle ?? props.label, defaultPath: model.value || undefined });
  if (typeof folder === "string") model.value = folder;
}
</script>

<template>
  <DialogField :label="label">
    <span class="flex gap-5">
      <DialogInput
        v-model="model"
        class="flex-1 min-w-0"
        spellcheck="false"
        :disabled="disabled"
        :problem="!!problem"
      />
      <Button type="button" :disabled="disabled" @click="browse"><FolderOpenIcon :size="14" aria-hidden="true" />{{ t("common.browse") }}</Button>
    </span>
    <FieldHint v-if="problem" problem role="alert">{{ problem }}</FieldHint>
  </DialogField>
</template>
