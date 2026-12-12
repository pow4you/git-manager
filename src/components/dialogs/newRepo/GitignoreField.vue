<script setup lang="ts">
// Box: a .gitignore template from GitHub, or none.
import { t } from "@/i18n";
import DialogField from "../shared/DialogField.vue";
import DialogSelect from "../shared/DialogSelect.vue";
import FieldHint from "../shared/FieldHint.vue";
import { useNewRepo } from "./newRepo";

const r = useNewRepo();
</script>

<template>
  <DialogField :label="t('dialogs.newRepo.gitignore')">
    <DialogSelect v-model="r.gitignore" :disabled="r.busy || !r.templates.length">
      <option value="">{{ t("dialogs.newRepo.none") }}</option>
      <option v-for="tpl in r.templates" :key="tpl" :value="tpl">{{ tpl }}</option>
    </DialogSelect>
    <FieldHint v-if="r.templateError">{{ t("dialogs.newRepo.templatesFailed", { error: r.templateError }) }}</FieldHint>
  </DialogField>
</template>
