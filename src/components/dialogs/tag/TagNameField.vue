<script setup lang="ts">
// Box: the tag's name, suggested as the next version after the newest one; says why a name
// cannot be used.
import { t } from "@/i18n";
import DialogField from "../shared/DialogField.vue";
import DialogInput from "../shared/DialogInput.vue";
import FieldHint from "../shared/FieldHint.vue";
import { useTag } from "./tag";

const tag = useTag();
</script>

<template>
  <DialogField :label="t('dialogs.tag.name')">
    <DialogInput v-model="tag.name" autoselect spellcheck="false" :placeholder="t('dialogs.tag.namePlaceholder')" :disabled="tag.busy" />
    <FieldHint v-if="tag.nameProblem" problem>{{ tag.nameProblem }}</FieldHint>
  </DialogField>
</template>
