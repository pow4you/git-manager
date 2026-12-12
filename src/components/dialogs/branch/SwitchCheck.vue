<script setup lang="ts">
// Element: whether to switch to the new branch, and what that keeps.
import { t } from "@/i18n";
import DialogCheck from "../shared/DialogCheck.vue";
import FieldHint from "../shared/FieldHint.vue";
import { useBranch } from "./branch";

const b = useBranch();
</script>

<template>
  <DialogCheck v-model="b.switchTo" :disabled="b.busy">
    {{ t("dialogs.branch.switchTo") }}
    <FieldHint>{{ t("dialogs.branch.switchHint") }}</FieldHint>
  </DialogCheck>
</template>
