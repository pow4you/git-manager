<script setup lang="ts">
// A folder path with a Browse button that opens the system folder picker.
import { open as openDialog } from "@tauri-apps/plugin-dialog";

const props = defineProps<{ label: string; disabled?: boolean; pickerTitle?: string }>();
const model = defineModel<string>({ required: true });

async function browse() {
  const folder = await openDialog({ directory: true, title: props.pickerTitle ?? props.label, defaultPath: model.value || undefined });
  if (typeof folder === "string") model.value = folder;
}
</script>

<template>
  <label class="field">
    <span class="muted">{{ label }}</span>
    <span class="row">
      <input v-model="model" type="text" spellcheck="false" :disabled="disabled" />
      <button type="button" :disabled="disabled" @click="browse">Browse...</button>
    </span>
  </label>
</template>

<style scoped>
.row {
  display: flex;
  gap: 0.375rem;
}

.row input {
  flex: 1;
  min-width: 0;
}
</style>
