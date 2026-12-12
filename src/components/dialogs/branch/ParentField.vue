<script setup lang="ts">
// Box: the branch the new one is grouped under, or none.
import { t } from "@/i18n";
import { useRepoStore } from "@/stores/repo";
import DialogField from "../shared/DialogField.vue";
import DialogSelect from "../shared/DialogSelect.vue";
import { useBranch } from "./branch";

const b = useBranch();
const repo = useRepoStore();
</script>

<template>
  <DialogField v-if="repo.localBranches.length" :label="t('dialogs.branch.parent')">
    <DialogSelect v-model="b.parent" :disabled="b.busy" :title="t('dialogs.branch.parentTitle')">
      <option value="">{{ t("dialogs.branch.noParent") }}</option>
      <option v-for="p in repo.localBranches" :key="p" :value="p">{{ p }}</option>
    </DialogSelect>
  </DialogField>
</template>
