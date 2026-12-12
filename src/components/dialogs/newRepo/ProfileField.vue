<script setup lang="ts">
// Box: the profile the first commit is made with, or the global git identity.
import { t } from "@/i18n";
import DialogField from "../shared/DialogField.vue";
import DialogSelect from "../shared/DialogSelect.vue";
import { useNewRepo } from "./newRepo";

const r = useNewRepo();
</script>

<template>
  <DialogField :label="t('dialogs.newRepo.commitAs')">
    <DialogSelect v-model="r.profile" :disabled="r.busy">
      <option value="">{{ t("dialogs.newRepo.globalIdentity") }}</option>
      <option v-for="p in r.profiles" :key="p.id" :value="p.id">{{ p.label }}: {{ p.name }} &lt;{{ p.email }}&gt;</option>
    </DialogSelect>
  </DialogField>
</template>
