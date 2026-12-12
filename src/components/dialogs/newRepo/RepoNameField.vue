<script setup lang="ts">
// Box: the new repository's folder name, with the full path it gets or why the name cannot be used.
import { t } from "@/i18n";
import DialogField from "../shared/DialogField.vue";
import DialogInput from "../shared/DialogInput.vue";
import FieldHint from "../shared/FieldHint.vue";
import { useNewRepo } from "./newRepo";

const r = useNewRepo();
</script>

<template>
  <DialogField :label="t('dialogs.newRepo.name')">
    <DialogInput v-model="r.name" autofocus spellcheck="false" placeholder="my-project" :disabled="r.busy" />
    <FieldHint v-if="r.nameProblem" problem>{{ r.nameProblem }}</FieldHint>
    <FieldHint v-else-if="r.name.trim()" class="path">{{ r.target }}</FieldHint>
  </DialogField>
</template>

<style scoped>
.path {
  font-family: var(--mono);
  overflow-wrap: anywhere;
}
</style>
