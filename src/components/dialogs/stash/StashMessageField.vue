<script setup lang="ts">
// Box: the stash's message; empty takes git's default, named after the branch.
import { t } from "@/i18n";
import DialogField from "../shared/DialogField.vue";
import DialogInput from "../shared/DialogInput.vue";
import { useStash } from "./stash";

const stash = useStash();
</script>

<template>
  <DialogField :label="t('dialogs.stash.message')">
    <DialogInput
      v-model="stash.message"
      autofocus
      :placeholder="stash.branch ? t('dialogs.stash.placeholderBranch', { branch: stash.branch }) : t('dialogs.stash.placeholder')"
      :disabled="stash.busy"
    />
  </DialogField>
</template>
