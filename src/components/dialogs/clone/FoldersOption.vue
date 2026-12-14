<script setup lang="ts">
// Box: every folder, or picked next (`--sparse`: the top-level files first, folders after).
import { t } from "@/i18n";
import ChoiceLabel from "../shared/ChoiceLabel.vue";
import { useClone } from "./clone";
import OptionRow from "./OptionRow.vue";

const c = useClone();
</script>

<template>
  <OptionRow :label="t('dialogs.clone.options.folders')">
    <ChoiceLabel><input v-model="c.choices.folders" type="radio" name="folders" value="all" :disabled="c.busy" />{{ t("dialogs.clone.options.allFolders") }}</ChoiceLabel>
    <ChoiceLabel><input v-model="c.choices.folders" type="radio" name="folders" value="pick" :disabled="c.busy" />{{ t("dialogs.clone.options.pickFolders") }}</ChoiceLabel>
    <template v-if="c.choices.folders === 'pick'" #hint>{{ t("dialogs.clone.options.foldersHint") }}</template>
  </OptionRow>
</template>
