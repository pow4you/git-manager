<script setup lang="ts">
// Box: the folder the clone goes in, with its full path.
import { t } from "@/i18n";
import DialogField from "../shared/DialogField.vue";
import DialogInput from "../shared/DialogInput.vue";
import FieldHint from "../shared/FieldHint.vue";
import { useClone } from "./clone";

const c = useClone();
</script>

<template>
  <DialogField :label="t('dialogs.clone.folderName')">
    <DialogInput v-model="c.folder" spellcheck="false" :disabled="c.busy" />
    <FieldHint v-if="c.folder.trim()" class="path">{{ c.target }}</FieldHint>
  </DialogField>
</template>

<style scoped>
.path {
  font-family: var(--mono);
  overflow-wrap: anywhere;
}
</style>
