<script setup lang="ts">
// Box: the branch name, selected on open and when a name is suggested, and what git says is
// wrong with it.
import { t } from "@/i18n";
import DialogField from "../shared/DialogField.vue";
import DialogInput from "../shared/DialogInput.vue";
import FieldHint from "../shared/FieldHint.vue";
import { useBranch } from "./branch";

const b = useBranch();
</script>

<template>
  <DialogField :label="t('dialogs.branch.name')">
    <DialogInput v-model="b.name" autoselect spellcheck="false" autocomplete="off" :disabled="b.busy" />
    <FieldHint v-if="b.problem" problem>{{ b.problem }}</FieldHint>
  </DialogField>
</template>
