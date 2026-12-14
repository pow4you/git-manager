<script setup lang="ts">
// Box: how much history to clone: all, the last N commits (`--depth`), or since a date
// (`--shallow-since`).
import { t } from "@/i18n";
import ChoiceLabel from "../shared/ChoiceLabel.vue";
import InlineInput from "../shared/InlineInput.vue";
import { useClone } from "./clone";
import OptionRow from "./OptionRow.vue";

const c = useClone();
</script>

<template>
  <OptionRow :label="t('dialogs.clone.options.history')">
    <ChoiceLabel><input v-model="c.choices.history" type="radio" name="history" value="all" :disabled="c.busy" />{{ t("dialogs.clone.options.allHistory") }}</ChoiceLabel>
    <ChoiceLabel>
      <input v-model="c.choices.history" type="radio" name="history" value="depth" :disabled="c.busy" />{{ t("dialogs.clone.options.last") }}
      <InlineInput v-model="c.choices.depth" type="number" :min="1" :disabled="c.busy || c.choices.history !== 'depth'" />
      {{ t("dialogs.clone.options.commits") }}
    </ChoiceLabel>
    <ChoiceLabel>
      <input v-model="c.choices.history" type="radio" name="history" value="since" :disabled="c.busy" />{{ t("dialogs.clone.options.since") }}
      <InlineInput v-model="c.choices.since" type="date" :disabled="c.busy || c.choices.history !== 'since'" />
    </ChoiceLabel>
    <template v-if="c.choices.history !== 'all'" #hint>{{ t("dialogs.clone.options.historyHint") }}</template>
  </OptionRow>
</template>
