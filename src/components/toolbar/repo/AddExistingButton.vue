<script setup lang="ts">
// Element: picks a folder that holds a git repository and opens it.
import { FolderOpenIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import Button from "@/components/ui/Button.vue";
import { useDropdown } from "@/components/ui/dropdown";

const repos = useRepositoriesVM();
const dropdown = useDropdown();

function add() {
  dropdown?.close();
  void repos.addExisting();
}
</script>

<template>
  <Button :title="t('toolbar.repo.addExistingTitle')" @click="add"><FolderOpenIcon :size="14" aria-hidden="true" />{{ t("toolbar.repo.addExisting") }}</Button>
</template>
