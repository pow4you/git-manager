<script setup lang="ts">
// Box: the branch the commit goes to; the checked-out one is marked.
import { t } from "@/i18n";
import DialogField from "../shared/DialogField.vue";
import DialogSelect from "../shared/DialogSelect.vue";
import { useCommitTarget } from "./commitTarget";

const c = useCommitTarget();
</script>

<template>
  <DialogField :label="t('dialogs.commitTarget.branch')">
    <DialogSelect v-model="c.target" :disabled="c.busy">
      <option v-for="b in c.targets" :key="b" :value="b">
        {{ b === c.current ? t("dialogs.commitTarget.currentBranch", { branch: b }) : b }}
      </option>
    </DialogSelect>
  </DialogField>
</template>
