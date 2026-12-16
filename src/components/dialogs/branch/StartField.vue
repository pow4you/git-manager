<script setup lang="ts">
// Box: where the new branch starts: the picked commit, the current branch, or another branch.
import { t } from "@/i18n";
import DialogField from "../shared/DialogField.vue";
import DialogSelect from "../shared/DialogSelect.vue";
import { useBranch } from "./branch";
import SelectOption from "@/components/ui/SelectOption.vue";

const b = useBranch();
</script>

<template>
  <DialogField :label="t('dialogs.branch.startFrom')">
    <DialogSelect v-model="b.start" :disabled="b.busy">
      <SelectOption v-if="b.isCommit" :value="b.start">{{ t("dialogs.branch.commit", { label: b.commitLabel }) }}</SelectOption>
      <SelectOption v-for="s in b.startOptions" :key="s" :value="s">
        {{ s === b.current ? t("dialogs.branch.currentBranch", { branch: s }) : s }}
      </SelectOption>
    </DialogSelect>
  </DialogField>
</template>
