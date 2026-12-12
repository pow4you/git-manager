<script setup lang="ts">
// Element: opens the Clean up branches dialog.
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useRepoStore } from "@/stores/repo";

const dialogs = useDialogsStore();
const repo = useRepoStore();
</script>

<template>
  <button :disabled="!repo.branchInfo" @click="dialogs.open('cleanup')">{{ t("sidebar.cleanup") }}</button>
</template>
