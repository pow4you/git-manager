<script setup lang="ts">
// Element: "+" in the Stashes header: stashes the uncommitted changes.
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useRepoStore } from "@/stores/repo";
import AddButton from "@/components/ui/AddButton.vue";

const dialogs = useDialogsStore();
const repo = useRepoStore();
</script>

<template>
  <AddButton
    :disabled="!repo.files.length"
    :title="repo.files.length ? t('sidebar.newStash') : t('sidebar.noChangesToStash')"
    :label="t('sidebar.newStashLabel')"
    @click="dialogs.open('stash')"
  />
</template>
