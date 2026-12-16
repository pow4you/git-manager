<script setup lang="ts">
// Element: picks a folder that holds a git repository and opens it.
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
  <Button :title="t('toolbar.repo.addExistingTitle')" @click="add">{{ t("toolbar.repo.addExisting") }}</Button>
</template>
