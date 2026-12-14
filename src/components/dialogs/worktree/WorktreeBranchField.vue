<script setup lang="ts">
// Box: whether the worktree gets a new branch, and its name. A branch that is checked out already
// (here or in another worktree) cannot be checked out twice, so then a new one is needed.
import { t } from "@/i18n";
import DialogCheck from "../shared/DialogCheck.vue";
import DialogInput from "../shared/DialogInput.vue";
import FieldHint from "../shared/FieldHint.vue";
import { useWorktree } from "./worktree";

const wt = useWorktree();
</script>

<template>
  <div class="branch-field">
    <DialogCheck v-model="wt.newBranch" :disabled="wt.busy || wt.taken">{{ t("dialogs.worktree.newBranch") }}</DialogCheck>
    <DialogInput
      v-if="wt.newBranch"
      v-model="wt.branchName"
      autoselect
      spellcheck="false"
      :placeholder="t('dialogs.worktree.branchPlaceholder')"
      :disabled="wt.busy"
    />
    <FieldHint v-if="wt.taken">{{ t("dialogs.worktree.taken", { branch: wt.start }) }}</FieldHint>
    <FieldHint v-else-if="wt.detached && !wt.newBranch">{{ t("dialogs.worktree.detached") }}</FieldHint>
  </div>
</template>

<style scoped>
.branch-field {
  display: flex;
  flex-direction: column;
  gap: var(--s5);
  margin-bottom: var(--s8);
}
</style>
