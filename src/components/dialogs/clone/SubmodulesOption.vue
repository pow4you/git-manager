<script setup lang="ts">
// Box: clone the submodules too (`--recurse-submodules`), with the same history and files options.
import { t } from "@/i18n";
import DialogCheck from "../shared/DialogCheck.vue";
import { useClone } from "./clone";
import OptionRow from "./OptionRow.vue";

const c = useClone();
</script>

<template>
  <OptionRow :label="t('dialogs.clone.options.submodules')">
    <DialogCheck v-model="c.choices.submodules" :disabled="c.busy">{{ t("dialogs.clone.options.withSubmodules") }}</DialogCheck>
  </OptionRow>
</template>
