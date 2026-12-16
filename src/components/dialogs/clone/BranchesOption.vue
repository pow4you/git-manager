<script setup lang="ts">
// Box: every branch, or one picked from the remote's branches (`--single-branch --branch`).
import { t } from "@/i18n";
import ChoiceLabel from "../shared/ChoiceLabel.vue";
import DialogSelect from "../shared/DialogSelect.vue";
import { useClone } from "./clone";
import OptionRow from "./OptionRow.vue";
import SelectOption from "@/components/ui/SelectOption.vue";

const c = useClone();
</script>

<template>
  <OptionRow :label="t('dialogs.clone.options.branches')">
    <ChoiceLabel><input v-model="c.choices.branches" type="radio" name="branches" value="all" :disabled="c.busy" />{{ t("dialogs.clone.options.allBranches") }}</ChoiceLabel>
    <ChoiceLabel><input v-model="c.choices.branches" type="radio" name="branches" value="one" :disabled="c.busy" />{{ t("dialogs.clone.options.oneBranch") }}</ChoiceLabel>
    <template v-if="c.choices.branches === 'one'">
      <span v-if="!c.source" class="muted">{{ t("dialogs.clone.options.pickSourceFirst") }}</span>
      <span v-else-if="c.headsLoading" class="muted">{{ t("dialogs.clone.options.loadingBranches") }}</span>
      <DialogSelect v-else-if="c.heads?.branches.length" v-model="c.choices.branch" :disabled="c.busy">
        <SelectOption v-for="b in c.heads.branches" :key="b" :value="b">
          {{ b === c.heads.default ? t("dialogs.clone.options.defaultBranch", { branch: b }) : b }}
        </SelectOption>
      </DialogSelect>
    </template>
    <template v-if="c.choices.branches === 'one' && c.headsError" #hint>
      <span class="problem">{{ c.headsError }}</span>
    </template>
  </OptionRow>
</template>

<style scoped>
.problem {
  color: var(--danger);
}
</style>
