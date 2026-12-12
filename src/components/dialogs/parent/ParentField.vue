<script setup lang="ts">
// Box: the parent branch: none, or any local branch that is not under this one.
import { t } from "@/i18n";
import DialogField from "../shared/DialogField.vue";
import DialogSelect from "../shared/DialogSelect.vue";
import { useParent } from "./parent";

const p = useParent();
</script>

<template>
  <DialogField :label="t('dialogs.parent.parent')">
    <DialogSelect v-model="p.parent" :disabled="p.busy">
      <option value="">{{ t("dialogs.parent.none") }}</option>
      <option v-for="b in p.options" :key="b" :value="b">{{ b }}</option>
    </DialogSelect>
  </DialogField>
</template>
