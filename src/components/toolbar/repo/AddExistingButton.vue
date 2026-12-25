<script setup lang="ts">
// Element: opens the dialog that adds a repository that is on this computer already.
import { FolderOpenIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import Button from "@/components/ui/Button.vue";
import { useDropdown } from "@/components/ui/dropdown";

const dropdown = useDropdown();

function add() {
  dropdown?.close();
  useDialogsStore().open("addRepo");
}
</script>

<template>
  <Button :title="t('toolbar.repo.addExistingTitle')" @click="add"><FolderOpenIcon :size="14" aria-hidden="true" />{{ t("toolbar.repo.addExisting") }}</Button>
</template>
