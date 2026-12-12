<script setup lang="ts">
// Element: opens Clone a repository.
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useDropdown } from "@/components/ui/dropdown";

const dialogs = useDialogsStore();
const dropdown = useDropdown();

function clone() {
  dropdown?.close();
  dialogs.open("clone");
}
</script>

<template>
  <button :title="t('toolbar.repo.cloneTitle')" @click="clone">{{ t("toolbar.repo.clone") }}</button>
</template>
