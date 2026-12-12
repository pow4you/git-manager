<script setup lang="ts">
// Box: the branch to update from; another one compares again.
import { t } from "@/i18n";
import DialogField from "../shared/DialogField.vue";
import DialogSelect from "../shared/DialogSelect.vue";
import { useSync } from "./sync";

const s = useSync();
</script>

<template>
  <DialogField :label="t('dialogs.sync.from')">
    <DialogSelect v-model="s.base" :disabled="s.loading">
      <option v-for="b in s.bases" :key="b" :value="b">{{ b }}</option>
    </DialogSelect>
  </DialogField>
</template>
