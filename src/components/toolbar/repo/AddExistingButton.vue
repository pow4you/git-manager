<script setup lang="ts">
// Element: picks a folder that holds a git repository and opens it.
import { FolderOpenIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { useReposStore } from "@/stores/repos";
import Button from "@/components/ui/Button.vue";
import { useDropdown } from "@/components/ui/dropdown";

const repos = useReposStore();
const dropdown = useDropdown();

function add() {
  dropdown?.close();
  void repos.addExisting();
}
</script>

<template>
  <Button :title="t('toolbar.repo.addExistingTitle')" @click="add"><FolderOpenIcon :size="14" aria-hidden="true" />{{ t("toolbar.repo.addExisting") }}</Button>
</template>
