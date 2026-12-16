<script setup lang="ts">
// Box: the account, owner, name, description and visibility of the new repository.
import { t } from "@/i18n";
import DialogCheck from "../shared/DialogCheck.vue";
import DialogField from "../shared/DialogField.vue";
import DialogInput from "../shared/DialogInput.vue";
import DialogSelect from "../shared/DialogSelect.vue";
import FieldHint from "../shared/FieldHint.vue";
import AccountField from "./AccountField.vue";
import { usePublish } from "./publish";
import SelectOption from "@/components/ui/SelectOption.vue";

const p = usePublish();
</script>

<template>
  <AccountField />
  <DialogField :label="t('dialogs.publish.owner')">
    <DialogSelect v-model="p.owner" :disabled="p.busy || !p.info">
      <SelectOption v-for="o in p.info?.owners ?? []" :key="o" :value="o">
        {{ o === p.account ? t("dialogs.publish.you", { owner: o }) : o }}
      </SelectOption>
    </DialogSelect>
  </DialogField>
  <DialogField :label="t('dialogs.publish.name')">
    <DialogInput v-model="p.name" spellcheck="false" :disabled="p.busy || !p.info" />
    <FieldHint v-if="p.nameProblem" problem>{{ p.nameProblem }}</FieldHint>
  </DialogField>
  <DialogField :label="t('dialogs.publish.description')">
    <DialogInput v-model="p.description" :disabled="p.busy || !p.info" />
  </DialogField>
  <DialogCheck v-model="p.isPrivate" :disabled="p.busy || !p.info">{{ t("dialogs.publish.private") }}</DialogCheck>
</template>
