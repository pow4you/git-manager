<script setup lang="ts">
// Box: a repository URL and the account to sign in with.
import { t } from "@/i18n";
import DialogField from "../shared/DialogField.vue";
import DialogInput from "../shared/DialogInput.vue";
import DialogSelect from "../shared/DialogSelect.vue";
import { useClone } from "./clone";

const c = useClone();
</script>

<template>
  <DialogField :label="t('dialogs.clone.repoUrl')">
    <DialogInput v-model="c.url" placeholder="https://github.com/owner/name.git" spellcheck="false" :disabled="c.busy" />
  </DialogField>
  <DialogField :label="t('dialogs.clone.signInAs')">
    <DialogSelect v-model="c.login" :disabled="c.busy">
      <option value="">{{ t("dialogs.clone.anyAccount") }}</option>
      <option v-for="a in c.accounts" :key="a" :value="a">{{ a }}</option>
    </DialogSelect>
  </DialogField>
</template>
