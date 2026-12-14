<script setup lang="ts">
// Box: a folder path with Browse, which opens the system folder picker.
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { t } from "@/i18n";
import DialogField from "./DialogField.vue";
import DialogInput from "./DialogInput.vue";

const props = defineProps<{ label: string; disabled?: boolean; pickerTitle?: string }>();
const model = defineModel<string>({ required: true });

async function browse() {
  const folder = await openDialog({ directory: true, title: props.pickerTitle ?? props.label, defaultPath: model.value || undefined });
  if (typeof folder === "string") model.value = folder;
}
</script>

<template>
  <DialogField :label="label">
    <span class="row">
      <DialogInput v-model="model" class="grow" spellcheck="false" :disabled="disabled" />
      <button type="button" :disabled="disabled" @click="browse">{{ t("common.browse") }}</button>
    </span>
  </DialogField>
</template>

<style scoped>
.row {
  display: flex;
  gap: var(--s5);
}

.grow {
  flex: 1;
  min-width: 0;
}
</style>
