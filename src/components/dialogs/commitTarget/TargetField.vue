<script setup lang="ts">
// Box: the branch the commit goes to; the checked-out one and those that
// would conflict are marked.
import { t } from "@/i18n";
import DialogField from "../shared/DialogField.vue";
import DialogSelect from "../shared/DialogSelect.vue";
import { useCommitTarget } from "./commitTarget";
import SelectOption from "@/components/ui/SelectOption.vue";

const c = useCommitTarget();

/** The branch, marked when it is the checked-out one and when the commit would conflict there. */
function label(b: string): string {
  const name = b === c.current ? t("dialogs.commitTarget.currentBranch", { branch: b }) : b;
  return c.conflictsOn(b).length ? t("dialogs.commitTarget.withConflicts", { branch: name }) : name;
}
</script>

<template>
  <DialogField :label="t('dialogs.commitTarget.branch')">
    <DialogSelect v-model="c.target" :disabled="c.busy">
      <SelectOption v-for="b in c.targets" :key="b" :value="b">
        {{ label(b) }}
      </SelectOption>
    </DialogSelect>
  </DialogField>
</template>
