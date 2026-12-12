<script setup lang="ts">
// Element: "+" in the Local (or Features) header: opens New branch.
import { t } from "@/i18n";
import { useOperationsStore } from "@/stores/operations";
import AddButton from "@/components/ui/AddButton.vue";

const operations = useOperationsStore();
</script>

<template>
  <AddButton :title="t('sidebar.newBranch')" :label="t('sidebar.newBranchLabel')" @click="operations.newBranch()" />
</template>
