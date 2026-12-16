<script setup lang="ts">
// Box: file contents now, or when needed (`--filter=blob:none`).
import { t } from "@/i18n";
import ChoiceLabel from "../shared/ChoiceLabel.vue";
import { useClone } from "./clone";
import OptionRow from "./OptionRow.vue";

const c = useClone();
</script>

<template>
  <OptionRow :label="t('dialogs.clone.options.files')">
    <ChoiceLabel><input v-model="c.choices.files" type="radio" name="files" value="all" :disabled="c.busy" />{{ t("dialogs.clone.options.allFiles") }}</ChoiceLabel>
    <ChoiceLabel><input v-model="c.choices.files" type="radio" name="files" value="needed" :disabled="c.busy" />{{ t("dialogs.clone.options.whenNeeded") }}</ChoiceLabel>
    <template v-if="c.choices.files === 'needed'" #hint>{{ t("dialogs.clone.options.filesHint") }}</template>
  </OptionRow>
</template>
